//! Real `git`-over-`ssh` integration: drives the actual `git` and `ssh`
//! binaries against a live `serve_on` instance to exercise auth, ownership,
//! push-create, and full-duplex streaming end to end.

use gitfee_db::Access;
use gitfee_db::Db;
use gitfee_git::Store;
use gitfee_ssh::{SshConfig, SshContext, serve_on};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Seed repo `repo_id` with one commit on `main` containing README.md ("# hi\n").
fn seed(store: &Store, repo_id: i64) {
    let path = store.ensure_repo_path(repo_id).unwrap();
    let repo = git2::Repository::open_bare(&path).unwrap();
    repo.set_head("refs/heads/main").unwrap();
    let sig = git2::Signature::new("T", "t@e.com", &git2::Time::new(1_700_000_000, 0)).unwrap();
    let readme = repo.blob(b"# hi\n").unwrap();
    let mut tb = repo.treebuilder(None).unwrap();
    tb.insert("README.md", readme, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(tb.write().unwrap()).unwrap();
    repo.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
        .unwrap();
}

/// Generate a throwaway ed25519 keypair at `<dir>/<name>` (private key 0600, as
/// ssh-keygen writes it). Returns (private key path, public key text).
fn gen_keypair(dir: &Path, name: &str) -> (PathBuf, String) {
    let priv_path = dir.join(name);
    let status = std::process::Command::new("ssh-keygen")
        .args(["-t", "ed25519", "-N", "", "-C", name, "-f"])
        .arg(&priv_path)
        .status()
        .unwrap();
    assert!(status.success(), "ssh-keygen failed");
    let pub_text = std::fs::read_to_string(priv_path.with_extension("pub")).unwrap();
    (priv_path, pub_text)
}

/// Build a local non-bare repo with one commit on `main` at `dir`.
fn local_repo_with_commit(dir: &Path, file: &str, content: &[u8]) {
    let git = |args: &[&str]| {
        let mut c = std::process::Command::new("git");
        c.arg("-C").arg(dir).args(args);
        c
    };
    std::fs::create_dir_all(dir).unwrap();
    assert!(
        std::process::Command::new("git")
            .args(["init", "-b", "main"])
            .arg(dir)
            .status()
            .unwrap()
            .success()
    );
    std::fs::write(dir.join(file), content).unwrap();
    assert!(git(&["add", "."]).status().unwrap().success());
    assert!(
        git(&[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@e.com",
            "commit",
            "-m",
            "pushed"
        ])
        .status()
        .unwrap()
        .success()
    );
}

/// `GIT_SSH_COMMAND` that pins the identity, disables host-key checking, and
/// targets our port without touching the agent or prompting.
fn ssh_command(priv_key: &Path, port: u16) -> String {
    format!(
        "ssh -i {} -o IdentitiesOnly=yes -o StrictHostKeyChecking=no \
         -o UserKnownHostsFile=/dev/null -o BatchMode=yes -p {}",
        priv_key.display(),
        port
    )
}

async fn git(
    dir: Option<&Path>,
    priv_key: &Path,
    port: u16,
    args: &[&str],
) -> std::process::Output {
    let mut c = tokio::process::Command::new("git");
    if let Some(d) = dir {
        c.arg("-C").arg(d);
    }
    c.args(args)
        .env("GIT_SSH_COMMAND", ssh_command(priv_key, port))
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .await
        .unwrap()
}

struct Fixture {
    port: u16,
    store: Arc<Store>,
    /// Repo id of the seeded `alice/site`.
    site: i64,
    db: Arc<Db>,
    _tmp: tempfile::TempDir,
}

/// Stand up a server on 127.0.0.1:0 with alice owning a seeded `alice/site`.
/// Returns the fixture; keys are added by the caller.
async fn serve_fixture() -> Fixture {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path().join("repos");
    std::fs::create_dir_all(&root).unwrap();

    let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
    let store = Arc::new(Store::new(&root));

    let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
    let site = db.create_repo(alice.id, "site", "public").await.unwrap();
    seed(&store, site.id);
    let vault = db.create_repo(alice.id, "vault", "private").await.unwrap();
    seed(&store, vault.id);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let port = addr.port();

    let config = SshConfig {
        addr: String::new(),
        host_key_path: tmp.path().join("host_ed25519"),
        push_create: true,
    };
    let ctx = SshContext {
        db: db.clone(),
        store: store.clone(),
    };
    tokio::spawn(async move {
        let _ = serve_on(listener, config, ctx).await;
    });

    Fixture {
        port,
        store,
        site: site.id,
        db,
        _tmp: tmp,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ssh_git_end_to_end() {
    let fx = serve_fixture().await;
    let keys = tempfile::TempDir::new().unwrap();
    let work = tempfile::TempDir::new().unwrap();

    // alice's key is registered; bob's is registered under bob; a third key is
    // generated but never registered.
    let (alice_key, alice_pub) = gen_keypair(keys.path(), "alice");
    let (bob_key, bob_pub) = gen_keypair(keys.path(), "bob");
    let (stranger_key, _stranger_pub) = gen_keypair(keys.path(), "stranger");

    let alice = fx.db.find_user_by_name("alice").await.unwrap().unwrap();
    fx.db.add_key(alice.id, "laptop", &alice_pub).await.unwrap();
    let bob = fx.db.create_user("bob", "b@e.co", "p").await.unwrap();
    fx.db.add_key(bob.id, "laptop", &bob_pub).await.unwrap();

    let url = |path: &str| format!("ssh://git@127.0.0.1:{}{}", fx.port, path);

    // 1) clone with the registered key succeeds and README matches.
    let clone_dir = work.path().join("clone");
    let out = git(
        None,
        &alice_key,
        fx.port,
        &[
            "clone",
            &url("/alice/site.git"),
            clone_dir.to_str().unwrap(),
        ],
    )
    .await;
    assert!(
        out.status.success(),
        "clone failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let readme = std::fs::read_to_string(clone_dir.join("README.md")).unwrap();
    assert_eq!(readme, "# hi\n");

    // 2) owner push lands a new ref on main.
    std::fs::write(clone_dir.join("more.txt"), b"more\n").unwrap();
    for args in [
        &["-c", "user.name=A", "config", "user.email", "a@e.co"] as &[&str],
        &["add", "."],
        &[
            "-c",
            "user.name=A",
            "-c",
            "user.email=a@e.co",
            "commit",
            "-m",
            "owner change",
        ],
    ] {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(&clone_dir)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    let out = git(
        Some(&clone_dir),
        &alice_key,
        fx.port,
        &["push", "origin", "main"],
    )
    .await;
    assert!(
        out.status.success(),
        "owner push failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bare = fx.store.path_for(fx.site);
    let repo = git2::Repository::open_bare(&bare).unwrap();
    let summary = repo
        .find_reference("refs/heads/main")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    assert_eq!(summary.summary().unwrap(), "owner change");

    // 3) a non-owner (bob) can clone alice/site over ssh — reads are public to
    //    any registered key, so upload-pack serves him — but cannot push back
    //    even as a fast-forward. The rejection must be attributable to the
    //    ownership gate, not to a non-fast-forward, so bob pushes a strict
    //    fast-forward that would otherwise land.
    let bob_clone = work.path().join("bob_clone");
    let out = git(
        None,
        &bob_key,
        fx.port,
        &[
            "clone",
            &url("/alice/site.git"),
            bob_clone.to_str().unwrap(),
        ],
    )
    .await;
    assert!(
        out.status.success(),
        "bob clone of a public repo failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // bob commits on top of alice's main: a would-be fast-forward push.
    std::fs::write(bob_clone.join("bob.txt"), b"bob\n").unwrap();
    for args in [
        &["add", "."] as &[&str],
        &[
            "-c",
            "user.name=B",
            "-c",
            "user.email=b@e.co",
            "commit",
            "-m",
            "bob change",
        ],
    ] {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(&bob_clone)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    let out = git(
        Some(&bob_clone),
        &bob_key,
        fx.port,
        &["push", "origin", "main"],
    )
    .await;
    assert!(
        !out.status.success(),
        "non-owner fast-forward push should have been rejected by the ownership gate"
    );
    // The gate held: with it removed this fast-forward would have advanced main,
    // so the tip must still be alice's last commit.
    let bare = fx.store.path_for(fx.site);
    let repo = git2::Repository::open_bare(&bare).unwrap();
    let tip = repo
        .find_reference("refs/heads/main")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    assert_eq!(
        tip.summary().unwrap(),
        "owner change",
        "the rejected push must not have advanced alice/site main"
    );

    // 3b) bob cannot push-to-create inside alice's namespace: the namespace
    //     gate denies it and nothing is written to disk or the database.
    let bob_ns = work.path().join("bob_ns");
    local_repo_with_commit(&bob_ns, "x.txt", b"x\n");
    let out = git(
        Some(&bob_ns),
        &bob_key,
        fx.port,
        &["push", &url("/alice/somenewrepo.git"), "main"],
    )
    .await;
    assert!(
        !out.status.success(),
        "push-create into another user's namespace should have been rejected"
    );
    // site is 1 and vault is 2, so a repo created here would have taken id 3.
    assert!(
        !fx.store.path_for(3).exists(),
        "a denied push-create must not create the bare repo on disk"
    );
    assert!(
        fx.db
            .find_repo_visible_to("alice", "somenewrepo", None)
            .await
            .unwrap()
            .is_none(),
        "a denied push-create must not create a repo row"
    );

    // 4) push-to-create under alice's own namespace works.
    let new_work = work.path().join("new_work");
    local_repo_with_commit(&new_work, "n.txt", b"n\n");
    let out = git(
        Some(&new_work),
        &alice_key,
        fx.port,
        &["push", &url("/alice/new.git"), "main"],
    )
    .await;
    assert!(
        out.status.success(),
        "push-create failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let new_row = fx.db.find_repo_visible_to("alice", "new", None).await.unwrap();
    assert!(
        new_row.is_some(),
        "push-create did not create the repo row"
    );
    let created = fx.store.path_for(new_row.unwrap().0.id);
    let repo = git2::Repository::open_bare(&created).unwrap();
    assert!(repo.find_reference("refs/heads/main").is_ok());

    // 5) an unregistered key cannot clone (auth fails).
    let deny_dir = work.path().join("deny");
    let out = git(
        None,
        &stranger_key,
        fx.port,
        &["clone", &url("/alice/site.git"), deny_dir.to_str().unwrap()],
    )
    .await;
    assert!(
        !out.status.success(),
        "clone with an unregistered key should have failed"
    );
    assert!(!deny_dir.join("README.md").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn private_repo_is_not_clonable_by_a_stranger() {
    let fx = serve_fixture().await;
    let keys = tempfile::TempDir::new().unwrap();
    let work = tempfile::TempDir::new().unwrap();

    let (alice_key, alice_pub) = gen_keypair(keys.path(), "alice");
    let (bob_key, bob_pub) = gen_keypair(keys.path(), "bob");

    let alice = fx.db.find_user_by_name("alice").await.unwrap().unwrap();
    fx.db.add_key(alice.id, "laptop", &alice_pub).await.unwrap();
    let bob = fx.db.create_user("bob", "b@e.co", "p").await.unwrap();
    fx.db.add_key(bob.id, "laptop", &bob_pub).await.unwrap();

    let url = format!("ssh://git@127.0.0.1:{}/alice/vault.git", fx.port);

    let bob_dest = work.path().join("bob-clone");
    let out = git(
        None,
        &bob_key,
        fx.port,
        &["clone", &url, bob_dest.to_str().unwrap()],
    )
    .await;
    assert!(!out.status.success(), "stranger cloned a private repo");

    let alice_dest = work.path().join("alice-clone");
    let out = git(
        None,
        &alice_key,
        fx.port,
        &["clone", &url, alice_dest.to_str().unwrap()],
    )
    .await;
    assert!(
        out.status.success(),
        "owner could not clone their own repo: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn write_collaborator_clones_and_pushes_a_private_repo_over_ssh() {
    let fx = serve_fixture().await;
    let keys = tempfile::TempDir::new().unwrap();
    let work = tempfile::TempDir::new().unwrap();

    let (bob_key, bob_pub) = gen_keypair(keys.path(), "bob");
    let bob = fx.db.create_user("bob", "b@e.co", "p").await.unwrap();
    fx.db.add_key(bob.id, "laptop", &bob_pub).await.unwrap();

    let url = format!("ssh://git@127.0.0.1:{}/alice/vault.git", fx.port);

    // A registered key is authentication, not authorization.
    let dest = work.path().join("no-grant");
    let out = git(None, &bob_key, fx.port, &["clone", &url, dest.to_str().unwrap()]).await;
    assert!(!out.status.success(), "cloned a private repo without a grant");

    let alice = fx.db.find_user_by_name("alice").await.unwrap().unwrap();
    let (vault, _) = fx
        .db
        .find_repo_visible_to("alice", "vault", Some(alice.id))
        .await
        .unwrap()
        .unwrap();
    fx.db
        .upsert_collaborator(&vault, bob.id, Access::Write)
        .await
        .unwrap();

    let dest = work.path().join("granted");
    let out = git(None, &bob_key, fx.port, &["clone", &url, dest.to_str().unwrap()]).await;
    assert!(
        out.status.success(),
        "clone failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    std::fs::write(dest.join("added.txt"), b"from bob\n").unwrap();
    assert!(git(Some(&dest), &bob_key, fx.port, &["add", "."]).await.status.success());
    let out = git(
        Some(&dest),
        &bob_key,
        fx.port,
        &["-c", "user.name=B", "-c", "user.email=b@e.co", "commit", "-m", "bob"],
    )
    .await;
    assert!(out.status.success());
    let out = git(Some(&dest), &bob_key, fx.port, &["push", "origin", "main"]).await;
    assert!(
        out.status.success(),
        "push failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    fx.db.remove_collaborator(vault.id, bob.id).await.unwrap();
    let dest = work.path().join("revoked");
    let out = git(None, &bob_key, fx.port, &["clone", &url, dest.to_str().unwrap()]).await;
    assert!(!out.status.success(), "revoked collaborator still cloned");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn read_collaborator_clones_but_cannot_push_over_ssh() {
    let fx = serve_fixture().await;
    let keys = tempfile::TempDir::new().unwrap();
    let work = tempfile::TempDir::new().unwrap();

    let (bob_key, bob_pub) = gen_keypair(keys.path(), "bob");
    let bob = fx.db.create_user("bob", "b@e.co", "p").await.unwrap();
    fx.db.add_key(bob.id, "laptop", &bob_pub).await.unwrap();

    let alice = fx.db.find_user_by_name("alice").await.unwrap().unwrap();
    let (vault, _) = fx
        .db
        .find_repo_visible_to("alice", "vault", Some(alice.id))
        .await
        .unwrap()
        .unwrap();
    fx.db
        .upsert_collaborator(&vault, bob.id, Access::Read)
        .await
        .unwrap();

    let url = format!("ssh://git@127.0.0.1:{}/alice/vault.git", fx.port);
    let dest = work.path().join("reader");
    let out = git(None, &bob_key, fx.port, &["clone", &url, dest.to_str().unwrap()]).await;
    assert!(out.status.success(), "read collaborator could not clone");

    std::fs::write(dest.join("added.txt"), b"from bob\n").unwrap();
    assert!(git(Some(&dest), &bob_key, fx.port, &["add", "."]).await.status.success());
    let out = git(
        Some(&dest),
        &bob_key,
        fx.port,
        &["-c", "user.name=B", "-c", "user.email=b@e.co", "commit", "-m", "bob"],
    )
    .await;
    assert!(out.status.success());
    let out = git(Some(&dest), &bob_key, fx.port, &["push", "origin", "main"]).await;
    assert!(!out.status.success(), "read collaborator pushed over ssh");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn after_a_transfer_the_old_owner_can_still_push() {
    // The transfer inserts a `write` grant for the previous owner. That grant
    // has to be real on the wire, not just a row: alice must still be able to
    // push to a repo she no longer owns - and to a directory that never moved,
    // because the path comes from the repo's id.
    let fx = serve_fixture().await;
    let keys = tempfile::TempDir::new().unwrap();
    let work = tempfile::TempDir::new().unwrap();

    let (alice_key, alice_pub) = gen_keypair(keys.path(), "alice");
    let alice = fx.db.find_user_by_name("alice").await.unwrap().unwrap();
    fx.db.add_key(alice.id, "laptop", &alice_pub).await.unwrap();

    let bob = fx.db.create_user("bob", "b@e.co", "p").await.unwrap();
    let (vault, _) = fx
        .db
        .find_repo_visible_to("alice", "vault", Some(alice.id))
        .await
        .unwrap()
        .unwrap();

    fx.db.propose_transfer(&vault, bob.id).await.unwrap();
    fx.db.accept_transfer(vault.id, bob.id).await.unwrap();

    // Bob owns it, and owns it as Owner - not merely Admin.
    let (_, bob_access) = fx
        .db
        .find_repo_visible_to("bob", "vault", Some(bob.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(bob_access, Access::Owner);

    // The URL is bob's now. Not a byte moved on disk.
    let url = format!("ssh://git@127.0.0.1:{}/bob/vault.git", fx.port);
    let dest = work.path().join("after-transfer");
    let out = git(None, &alice_key, fx.port, &["clone", &url, dest.to_str().unwrap()]).await;
    assert!(
        out.status.success(),
        "the previous owner could not clone: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    std::fs::write(dest.join("from-alice.txt"), b"still here\n").unwrap();
    assert!(git(Some(&dest), &alice_key, fx.port, &["add", "."]).await.status.success());
    let out = git(
        Some(&dest),
        &alice_key,
        fx.port,
        &["-c", "user.name=A", "-c", "user.email=a@e.co", "commit", "-m", "alice"],
    )
    .await;
    assert!(out.status.success());
    let out = git(Some(&dest), &alice_key, fx.port, &["push", "origin", "main"]).await;
    assert!(
        out.status.success(),
        "the previous owner's write grant did not survive the transfer: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
