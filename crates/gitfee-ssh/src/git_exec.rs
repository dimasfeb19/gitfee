use crate::handler::Backend;
use gitfee_db::{Access, Db, DbError};
use gitfee_git::Store;
use russh::Channel;
use russh::server::Msg;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncWriteExt, copy};
use tokio::process::Command;

pub enum Service {
    /// git-upload-pack (clone/fetch)
    Upload,
    /// git-receive-pack (push)
    Receive,
}

/// Parse `git-upload-pack '<path>'` / `git-receive-pack '<path>'` (also the
/// space form `git upload-pack ...`). Returns (service, owner, name) or None.
pub fn parse_command(cmd: &str) -> Option<(Service, String, String)> {
    let cmd = cmd.trim();
    let (svc, rest) = if let Some(r) = cmd.strip_prefix("git-upload-pack ") {
        (Service::Upload, r)
    } else if let Some(r) = cmd.strip_prefix("git-receive-pack ") {
        (Service::Receive, r)
    } else if let Some(r) = cmd.strip_prefix("git upload-pack ") {
        (Service::Upload, r)
    } else if let Some(r) = cmd.strip_prefix("git receive-pack ") {
        (Service::Receive, r)
    } else {
        return None;
    };
    let path = rest.trim().trim_matches('\'').trim_matches('"');
    let path = path.trim_start_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    Some((svc, owner.to_string(), name.to_string()))
}

/// Authorize the service for `user_id` and return the on-disk repo path.
/// Denial and absence are reported the same way.
pub async fn authorize(
    db: &Db,
    store: &Store,
    push_create: bool,
    svc: &Service,
    owner: &str,
    name: &str,
    user_id: i64,
) -> Result<PathBuf, String> {
    match svc {
        Service::Upload => {
            let (repo, access) = db
                .find_repo_visible_to(owner, name, Some(user_id))
                .await
                .map_err(|_| "internal error".to_string())?
                .ok_or_else(|| "repository not found".to_string())?;
            if access < Access::Read {
                return Err("repository not found".to_string());
            }
            store
                .repo_path(&repo.owner, &repo.name)
                .map_err(|_| "repository not found".to_string())
        }
        Service::Receive => {
            let user = db
                .find_user(user_id)
                .await
                .map_err(|_| "internal error".to_string())?
                .ok_or_else(|| "internal error".to_string())?;
            match db
                .find_repo_visible_to(owner, name, Some(user.id))
                .await
                .map_err(|_| "internal error".to_string())?
            {
                Some((repo, access)) => {
                    if access < Access::Read {
                        return Err("repository not found".to_string());
                    }
                    if access < Access::Write {
                        return Err("you do not own this repository".to_string());
                    }
                    store
                        .repo_path(&repo.owner, &repo.name)
                        .map_err(|_| "repository not found".to_string())
                }
                None => {
                    if !push_create {
                        return Err("repository not found".to_string());
                    }
                    if !owner.eq_ignore_ascii_case(&user.username) {
                        return Err("repository not found".to_string());
                    }
                    let repo = match db.create_repo(user.id, name, "public").await {
                        Ok(r) => r,
                        Err(DbError::InvalidName) => {
                            return Err("invalid repository name".to_string());
                        }
                        Err(DbError::Conflict) => {
                            // created concurrently between the find and the insert; re-resolve
                            match db.find_repo_visible_to(owner, name, Some(user.id)).await {
                                Ok(Some((r, access))) if access >= Access::Write => {
                                    return store
                                        .repo_path(&r.owner, &r.name)
                                        .map_err(|_| "repository not found".to_string());
                                }
                                _ => return Err("you do not own this repository".to_string()),
                            }
                        }
                        Err(_) => return Err("could not create repository".to_string()),
                    };
                    match store.ensure_repo_path(&repo.owner, &repo.name) {
                        Ok(p) => Ok(p),
                        Err(_) => {
                            let _ = db.delete_repo(repo.id).await;
                            Err("could not initialize repository".to_string())
                        }
                    }
                }
            }
        }
    }
}

pub fn git_program(svc: &Service) -> &'static str {
    match svc {
        Service::Upload => "git-upload-pack",
        Service::Receive => "git-receive-pack",
    }
}

/// Parse and authorize the command, then run the git subprocess piped
/// full-duplex over the SSH channel: client bytes feed the child's stdin, the
/// child's stdout goes to the channel and its stderr to the extended (stderr)
/// stream. On completion the child's exit code is reported and the channel is
/// closed.
pub async fn run(mut channel: Channel<Msg>, cmd: &str, backend: Backend, user_id: i64) {
    let Some((svc, owner, name)) = parse_command(cmd) else {
        fail(&channel, "unsupported command\n").await;
        return;
    };
    let path = match authorize(
        &backend.db,
        &backend.store,
        backend.push_create,
        &svc,
        &owner,
        &name,
        user_id,
    )
    .await
    {
        Ok(p) => p,
        Err(msg) => {
            fail(&channel, &format!("{msg}\n")).await;
            return;
        }
    };

    let mut child = match Command::new(git_program(&svc))
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => {
            fail(&channel, "failed to start git\n").await;
            return;
        }
    };

    let mut child_stdin = child.stdin.take().expect("stdin piped");
    let mut child_stdout = child.stdout.take().expect("stdout piped");
    let mut child_stderr = child.stderr.take().expect("stderr piped");

    // The reader borrows the channel mutably (and holds that borrow until it is
    // dropped), so confine the streaming to a scope that ends before the exit
    // sequence, which needs the channel again. The writers own channel handles
    // ('static), so create them first, while the channel is still free.
    //
    // git frames its own pack protocol: the subprocess stops reading stdin once
    // the negotiation/pack is complete and exits without the client ever closing
    // its write half. Completion is therefore driven by the child exiting and
    // its output draining; the stdin pump is cancelled at that point rather than
    // awaited, since awaiting it would hang until the client closed the channel.
    let code = {
        let mut ch_stdout = channel.make_writer();
        let mut ch_stderr = channel.make_writer_ext(Some(1));
        let mut ch_reader = channel.make_reader();

        let to_child = async {
            let _ = copy(&mut ch_reader, &mut child_stdin).await;
            let _ = child_stdin.shutdown().await;
            // Park so an idle client never resolves the select; only the child
            // finishing ends the exchange.
            std::future::pending::<()>().await;
        };
        let child_done = async {
            let to_client = async { copy(&mut child_stdout, &mut ch_stdout).await };
            let err_to_client = async {
                let _ = copy(&mut child_stderr, &mut ch_stderr).await;
            };
            let (out_res, _) = tokio::join!(to_client, err_to_client);
            // Drop the read halves so git can't block writing into a pipe whose
            // consumer has gone away; a blocked write would otherwise wedge
            // child.wait() forever and leak the task plus the git process.
            drop(child_stdout);
            drop(child_stderr);
            // If streaming to the client failed part-way (client vanished
            // mid-stream), make sure the child is reaped rather than left
            // hanging. A clean EOF leaves git to exit on its own so its real
            // status is preserved.
            if out_res.is_err() && child.try_wait().ok().flatten().is_none() {
                let _ = child.start_kill();
            }
            child.wait().await.ok().and_then(|s| s.code()).unwrap_or(1) as u32
        };

        tokio::select! {
            code = child_done => code,
            _ = to_child => unreachable!("stdin pump never resolves"),
        }
    };
    let _ = channel.exit_status(code).await;
    let _ = channel.eof().await;
    let _ = channel.close().await;
}

/// Report an error on the channel's stderr stream, then close it with a
/// non-zero exit status.
async fn fail(channel: &Channel<Msg>, msg: &str) {
    let mut stderr = channel.make_writer_ext(Some(1));
    let _ = stderr.write_all(msg.as_bytes()).await;
    let _ = stderr.shutdown().await;
    let _ = channel.exit_status(1).await;
    let _ = channel.eof().await;
    let _ = channel.close().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn fixture() -> (Db, Store, tempfile::TempDir) {
        let tmp = tempfile::TempDir::new().unwrap();
        let db = Db::connect("sqlite::memory:").await.unwrap();
        let store = Store::new(tmp.path());
        (db, store, tmp)
    }

    #[tokio::test]
    async fn receive_private_and_missing_are_indistinguishable() {
        let (db, store, _tmp) = fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "secret", "private").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();

        // rule 3: private repo bob cannot read
        let private =
            authorize(&db, &store, true, &Service::Receive, "alice", "secret", bob.id).await;
        // rule 4: missing repo in another namespace, push-create on
        let missing =
            authorize(&db, &store, true, &Service::Receive, "alice", "ghost", bob.id).await;

        assert_eq!(private, Err("repository not found".to_string()));
        assert_eq!(private, missing);
    }

    #[tokio::test]
    async fn receive_public_non_owner_stays_distinct() {
        let (db, store, _tmp) = fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "open", "public").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();

        // rule 2: public repo bob cannot write, but existence is public knowledge
        let public =
            authorize(&db, &store, true, &Service::Receive, "alice", "open", bob.id).await;
        assert_eq!(public, Err("you do not own this repository".to_string()));
    }

    #[tokio::test]
    async fn write_collaborator_may_push_over_ssh() {
        let (db, store, _tmp) = fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "secret", "private").await.unwrap();
        store.ensure_repo_path("alice", "secret").unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Write).await.unwrap();

        assert!(authorize(&db, &store, false, &Service::Receive, "alice", "secret", bob.id).await.is_ok());
        assert!(authorize(&db, &store, false, &Service::Upload, "alice", "secret", bob.id).await.is_ok());
    }

    #[tokio::test]
    async fn read_collaborator_may_fetch_but_not_push_over_ssh() {
        let (db, store, _tmp) = fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "secret", "private").await.unwrap();
        store.ensure_repo_path("alice", "secret").unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Read).await.unwrap();

        assert!(authorize(&db, &store, false, &Service::Upload, "alice", "secret", bob.id).await.is_ok());
        let err = authorize(&db, &store, false, &Service::Receive, "alice", "secret", bob.id).await.unwrap_err();
        // He can see it, so the denial may admit the repo exists.
        assert_eq!(err, "you do not own this repository");
    }

    #[tokio::test]
    async fn stranger_still_cannot_see_a_private_repo_over_ssh() {
        let (db, store, _tmp) = fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "secret", "private").await.unwrap();
        store.ensure_repo_path("alice", "secret").unwrap();

        let err = authorize(&db, &store, false, &Service::Upload, "alice", "secret", bob.id).await.unwrap_err();
        assert_eq!(err, "repository not found");
    }
}
