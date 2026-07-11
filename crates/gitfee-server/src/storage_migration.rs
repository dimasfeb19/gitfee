use gitfee_db::Db;
use gitfee_git::Store;
use std::path::Path;

/// The layout version written to `<root>/.gitfee-layout` once repos are
/// addressed by id.
const LAYOUT_VERSION: &str = "2";

/// Move any `<root>/<owner>/<name>.git` left over from the name-based layout to
/// its shard path under the id-based one.
///
/// Guarded by a marker file rather than by inspecting the directory shape,
/// because that inspection is ambiguous: an owner named `0a` is
/// indistinguishable from a shard directory.
pub async fn migrate_to_id_layout(root: &Path, db: &Db, store: &Store) -> std::io::Result<()> {
    let marker = root.join(".gitfee-layout");
    if marker.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(root)?;

    for owner_entry in std::fs::read_dir(root)?.flatten() {
        // `Path::is_dir` (unlike `DirEntry::file_type`, which is lstat-based)
        // follows symlinks, so an owner directory that is itself a symlink to
        // a directory is still treated as one instead of being silently
        // skipped.
        if !owner_entry.path().is_dir() {
            continue;
        }
        let owner = owner_entry.file_name().to_string_lossy().to_string();
        if owner.starts_with('.') {
            continue;
        }
        for repo_entry in std::fs::read_dir(owner_entry.path())?.flatten() {
            // `Path::is_dir` follows symlinks, unlike `DirEntry::file_type`
            // (lstat-based). A plain file named `x.git` still fails this
            // check, but a repo an admin relocated to another volume via
            // `ln -s` is correctly recognized as a directory and migrated
            // (as the symlink, which `fs::rename` then relocates) instead of
            // being silently skipped before the database lookup ever runs.
            if !repo_entry.path().is_dir() {
                continue;
            }
            let dir = repo_entry.file_name().to_string_lossy().to_string();
            let Some(name) = dir.strip_suffix(".git") else {
                continue;
            };
            // `None` as the viewer still resolves the row for a private repo;
            // it only reports Access::None. The migration does not care about
            // access, it cares that the row exists.
            let id = match db.find_repo_visible_to(&owner, name, None).await {
                Ok(Some((repo, _))) => repo.id,
                Ok(None) => {
                    eprintln!(
                        "gitfee: {owner}/{name}.git is on disk with no database row; leaving it in place"
                    );
                    continue;
                }
                // A database hiccup is not "no row". Abort before the marker is
                // written so a retry resumes instead of leaving this repo
                // permanently stranded in the old layout.
                Err(e) => return Err(std::io::Error::other(e)),
            };
            let dest = store.path_for(id);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::rename(repo_entry.path(), &dest)?;
            println!("gitfee: migrated {owner}/{name}.git -> {}", dest.display());
        }
        // Only removes it if the migration emptied it; an owner directory that
        // still holds an orphan stays.
        let _ = std::fs::remove_dir(owner_entry.path());
    }

    std::fs::write(&marker, LAYOUT_VERSION)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitfee_db::Db;
    use std::sync::Arc;

    /// Build an old-layout bare repo at `<root>/<owner>/<name>.git`.
    fn seed_old_layout(root: &Path, owner: &str, name: &str) {
        let path = root.join(owner).join(format!("{name}.git"));
        std::fs::create_dir_all(&path).unwrap();
        let repo = git2::Repository::init_bare(&path).unwrap();
        let sig =
            git2::Signature::new("T", "t@e.com", &git2::Time::new(1_700_000_000, 0)).unwrap();
        let blob = repo.blob(b"# hi\n").unwrap();
        let mut tb = repo.treebuilder(None).unwrap();
        tb.insert("README.md", blob, git2::FileMode::Blob.into()).unwrap();
        let tree = repo.find_tree(tb.write().unwrap()).unwrap();
        repo.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
            .unwrap();
    }

    #[tokio::test]
    async fn moves_an_old_layout_repo_to_its_shard_path_and_keeps_it_readable() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();
        seed_old_layout(root, "alice", "site");
        let store = Store::new(root);

        migrate_to_id_layout(root, &db, &store).await.unwrap();

        // Gone from the old path, present at the new one, and still a real repo.
        assert!(!root.join("alice").join("site.git").exists());
        assert!(store.repo_path(repo.id).is_ok());
        let opened = store.open(repo.id).unwrap();
        assert!(opened.summary().unwrap().branches.contains(&"main".to_string()));
    }

    #[tokio::test]
    async fn is_idempotent() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();
        seed_old_layout(root, "alice", "site");
        let store = Store::new(root);

        migrate_to_id_layout(root, &db, &store).await.unwrap();
        // A second run must be a no-op, not a re-move or a wipe.
        migrate_to_id_layout(root, &db, &store).await.unwrap();

        assert!(store.open(repo.id).is_ok());
        assert_eq!(std::fs::read_to_string(root.join(".gitfee-layout")).unwrap(), "2");
    }

    #[tokio::test]
    async fn migrates_a_private_repo_too() {
        // find_repo_visible_to(.., None) must still resolve the row for a
        // private repo, or private repos would be silently left behind.
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "vault", "private").await.unwrap();
        seed_old_layout(root, "alice", "vault");
        let store = Store::new(root);

        migrate_to_id_layout(root, &db, &store).await.unwrap();

        assert!(store.open(repo.id).is_ok());
    }

    #[tokio::test]
    async fn leaves_an_orphaned_repo_alone() {
        // On disk but not in the database. It is somebody's data; deciding its
        // fate is not the migration's job.
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        seed_old_layout(root, "ghost", "orphan");
        let store = Store::new(root);

        migrate_to_id_layout(root, &db, &store).await.unwrap();

        assert!(root.join("ghost").join("orphan.git").is_dir());
    }

    #[tokio::test]
    async fn a_second_run_does_no_work_because_the_marker_short_circuits_it() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "public").await.unwrap();
        seed_old_layout(root, "alice", "site");
        let store = Store::new(root);

        migrate_to_id_layout(root, &db, &store).await.unwrap();
        assert!(root.join(".gitfee-layout").exists());

        // Drop a sentinel repo into an old-layout path with a matching db row
        // *after* the marker exists. If the marker guard is ever removed (or
        // bypassed), this second run would migrate it.
        db.create_repo(alice.id, "second", "public").await.unwrap();
        seed_old_layout(root, "alice", "second");

        migrate_to_id_layout(root, &db, &store).await.unwrap();

        // Still at its old path: the marker short-circuited the second run
        // before it ever looked at the sentinel.
        assert!(root.join("alice").join("second.git").is_dir());
    }

    #[tokio::test]
    async fn a_database_error_aborts_before_the_marker_is_written() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "public").await.unwrap();
        seed_old_layout(root, "alice", "site");
        let store = Store::new(root);

        // Close the pool so the row lookup returns a genuine `DbError`
        // instead of `Ok(None)`.
        db.close().await;

        let err = migrate_to_id_layout(root, &db, &store).await.unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Other);

        // The repo must still be exactly where it was, and the marker must
        // not exist: a retry (once the database is healthy again) has to
        // resume, not find itself locked out by a marker written on a run
        // that never actually finished migrating anything.
        assert!(root.join("alice").join("site.git").is_dir());
        assert!(!root.join(".gitfee-layout").exists());
    }

    // `std::os::unix::fs::symlink` does not exist on non-unix targets, and
    // this project builds and ships on unix (macOS/Linux) only, so the gate
    // just documents that rather than papering over a portability gap.
    #[cfg(unix)]
    #[tokio::test]
    async fn migrates_a_symlinked_repo_and_keeps_it_reachable() {
        // Regression test: an admin who symlinks a repo to another volume
        // (a normal way to move a large repo off a full disk, and the shape
        // of many Docker bind-mount setups) must still end up with a
        // reachable repo. `DirEntry::file_type` is lstat-based, so it used
        // to report a symlink-to-directory as *not* a directory, which sent
        // the inner loop to `continue` before the database lookup even ran:
        // the repo was silently skipped, and the marker was still written,
        // permanently short-circuiting every future retry.
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path();
        let elsewhere = tempfile::TempDir::new().unwrap();

        // The real bare repo lives entirely outside the repos root.
        seed_old_layout(elsewhere.path(), "alice", "big");
        let real_repo = elsewhere.path().join("alice").join("big.git");

        // The tree the migration actually walks holds only a symlink to it.
        std::fs::create_dir_all(root.join("alice")).unwrap();
        std::os::unix::fs::symlink(&real_repo, root.join("alice").join("big.git")).unwrap();

        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "big", "public").await.unwrap();
        let store = Store::new(root);

        migrate_to_id_layout(root, &db, &store).await.unwrap();

        // Reachable at its shard path: `fs::rename` relocated the symlink
        // itself, and both `Store::repo_path`'s `is_dir()` check and
        // `git2::Repository::open_bare` follow it to the real data.
        let opened = store.open(repo.id).unwrap();
        assert!(opened.summary().unwrap().branches.contains(&"main".to_string()));
    }

    #[tokio::test]
    async fn a_fresh_install_just_writes_the_marker() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path().join("repos");
        let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
        let store = Store::new(&root);

        migrate_to_id_layout(&root, &db, &store).await.unwrap();

        assert_eq!(std::fs::read_to_string(root.join(".gitfee-layout")).unwrap(), "2");
    }
}
