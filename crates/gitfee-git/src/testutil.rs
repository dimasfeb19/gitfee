//! Test-only helpers for building fixture repositories on disk.
#![cfg(test)]

use crate::store::Store;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// The id `FixtureRepo::simple()` seeds. Tests that want a *missing* repo can
/// use any other id.
const FIXTURE_ID: i64 = 1;

/// A bare repo built inside a temp root at the shard path for `FIXTURE_ID`.
pub struct FixtureRepo {
    /// Kept alive so the temp dir isn't deleted for the fixture's lifetime (RAII guard).
    _tmp: TempDir,
    root: PathBuf,
}

impl FixtureRepo {
    /// Seed repo id 1 as a bare repo with one commit on `main` containing
    /// `README.md` ("# hello") and `src/main.rs` ("fn main() {}").
    pub fn simple() -> Self {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().to_path_buf();
        let repo_path = Store::new(&root).ensure_repo_path(FIXTURE_ID).unwrap();

        let repo = git2::Repository::open_bare(&repo_path).unwrap();
        repo.set_head("refs/heads/main").unwrap();

        let sig = git2::Signature::new(
            "Test User",
            "test@example.com",
            &git2::Time::new(1_700_000_000, 0),
        )
        .unwrap();

        // Build a tree with README.md and src/main.rs via the object db.
        let readme = repo.blob(b"# hello\n").unwrap();
        let main_rs = repo.blob(b"fn main() {}\n").unwrap();

        let mut src_builder = repo.treebuilder(None).unwrap();
        src_builder
            .insert("main.rs", main_rs, git2::FileMode::Blob.into())
            .unwrap();
        let src_tree = src_builder.write().unwrap();

        let mut root_builder = repo.treebuilder(None).unwrap();
        root_builder
            .insert("README.md", readme, git2::FileMode::Blob.into())
            .unwrap();
        root_builder
            .insert("src", src_tree, git2::FileMode::Tree.into())
            .unwrap();
        let tree_oid = root_builder.write().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();

        repo.commit(Some("refs/heads/main"), &sig, &sig, "initial commit", &tree, &[])
            .unwrap();

        Self { _tmp: tmp, root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn id(&self) -> i64 {
        FIXTURE_ID
    }
}
