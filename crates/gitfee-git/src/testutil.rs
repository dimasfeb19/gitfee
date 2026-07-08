//! Test-only helpers for building fixture repositories on disk.
#![cfg(test)]

use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A bare repo built inside a temp root laid out as `<root>/<owner>/<name>.git`.
pub struct FixtureRepo {
    /// Kept alive so the temp dir isn't deleted for the fixture's lifetime (RAII guard).
    _tmp: TempDir,
    root: PathBuf,
}

impl FixtureRepo {
    /// Create `<root>/<owner>/<name>.git` as a bare repo with one commit on `main`
    /// containing `README.md` ("# hello") and `src/main.rs` ("fn main() {}").
    pub fn simple(owner: &str, name: &str) -> Self {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().to_path_buf();
        let repo_path = root.join(owner).join(format!("{name}.git"));
        std::fs::create_dir_all(&repo_path).unwrap();

        let repo = git2::Repository::init_bare(&repo_path).unwrap();
        // Ensure HEAD points at main.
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
}
