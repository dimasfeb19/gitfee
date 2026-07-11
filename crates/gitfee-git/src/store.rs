use crate::GitError;
use crate::repo::Repo;
use std::path::PathBuf;

/// Repositories are addressed by `repos.id`, never by a name. That is what
/// makes transfer and rename database-only operations — and it is also why
/// there is no name validation here: a path segment derived from an `i64`
/// cannot carry `..`, a separator, or a NUL.
///
/// A `repo_id` can only be obtained by resolving the repo through the
/// database, and that resolution is what computes the access level — so
/// this store can never be asked to open a repo authorization has not
/// already ruled on.
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Store { root: root.into() }
    }

    /// Where repo `repo_id` lives: `<root>/<lo>/<hi>/<id>.git`.
    ///
    /// Pure: no I/O, no existence check. The shard comes from the id's low
    /// bytes, which spread a sequential counter evenly without a hash — ids
    /// 1..=256 land in 256 distinct directories.
    pub fn path_for(&self, repo_id: i64) -> PathBuf {
        let lo = (repo_id & 0xff) as u8;
        let hi = ((repo_id >> 8) & 0xff) as u8;
        self.root
            .join(format!("{lo:02x}"))
            .join(format!("{hi:02x}"))
            .join(format!("{repo_id}.git"))
    }

    pub fn repo_path(&self, repo_id: i64) -> Result<PathBuf, GitError> {
        let path = self.path_for(repo_id);
        if !path.is_dir() {
            return Err(GitError::RepoNotFound);
        }
        Ok(path)
    }

    /// The repo's path, creating it as a bare repo if it does not exist yet.
    /// Used by repo creation and by authenticated push-to-create.
    pub fn ensure_repo_path(&self, repo_id: i64) -> Result<PathBuf, GitError> {
        let path = self.path_for(repo_id);
        if !path.is_dir() {
            let mut opts = git2::RepositoryInitOptions::new();
            // libgit2 defaults HEAD to refs/heads/master regardless of the
            // system git's init.defaultBranch; pin it to "main" to match
            // this project's convention so a freshly pushed "main" branch
            // becomes the repo's default (and is checked out on clone).
            opts.bare(true).mkpath(true).no_reinit(true).initial_head("main");
            git2::Repository::init_opts(&path, &opts)?;
        }
        Ok(path)
    }

    /// Remove the repo's directory. Idempotent: a directory that is already
    /// gone is a success. Delete removes the database row first, so the only
    /// thing a retry can find is an absence.
    pub fn remove(&self, repo_id: i64) -> Result<(), GitError> {
        match std::fs::remove_dir_all(self.path_for(repo_id)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(GitError::Io(e)),
        }
    }

    pub fn open(&self, repo_id: i64) -> Result<Repo, GitError> {
        let path = self.repo_path(repo_id)?;
        let inner = git2::Repository::open_bare(&path).map_err(|_| GitError::RepoNotFound)?;
        Ok(Repo { inner })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FixtureRepo;

    #[test]
    fn path_for_is_sharded_on_the_low_bytes_of_the_id() {
        let store = Store::new("/srv/repos");
        assert_eq!(store.path_for(1), PathBuf::from("/srv/repos/01/00/1.git"));
        assert_eq!(store.path_for(255), PathBuf::from("/srv/repos/ff/00/255.git"));
        // 256 == 0x0100: low byte 0x00, second byte 0x01.
        assert_eq!(store.path_for(256), PathBuf::from("/srv/repos/00/01/256.git"));
        // 257 == 0x0101: both bytes 0x01 — the second shard level is real.
        assert_eq!(store.path_for(257), PathBuf::from("/srv/repos/01/01/257.git"));
    }

    #[test]
    fn sequential_ids_spread_across_shards() {
        // The whole point of sharding on the low byte: a sequential id counter
        // must not pile every repo into one directory.
        let store = Store::new("/srv/repos");
        let dirs: std::collections::HashSet<PathBuf> = (1..=1000)
            .map(|id| store.path_for(id).parent().unwrap().to_path_buf())
            .collect();
        assert!(dirs.len() >= 250, "expected a wide spread, got {} dirs", dirs.len());
    }

    #[test]
    fn open_missing_repo_is_not_found() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        assert!(matches!(store.open(999), Err(GitError::RepoNotFound)));
    }

    #[test]
    fn open_existing_repo_succeeds() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        assert!(store.open(fx.id()).is_ok());
    }

    #[test]
    fn repo_path_returns_dir_for_existing_repo() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        let p = store.repo_path(fx.id()).unwrap();
        assert!(p.is_dir());
        assert!(p.ends_with("1.git"));
    }

    #[test]
    fn repo_path_missing_is_not_found() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        assert!(matches!(store.repo_path(999), Err(GitError::RepoNotFound)));
    }

    #[test]
    fn ensure_repo_path_creates_missing_bare_repo() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        let p = store.ensure_repo_path(2).unwrap();
        assert!(p.is_dir());
        assert!(p.ends_with("2.git"));
        let repo = git2::Repository::open_bare(&p).unwrap();
        assert!(repo.is_bare());
    }

    #[test]
    fn remove_deletes_the_repo_and_is_idempotent() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        assert!(store.open(fx.id()).is_ok());

        store.remove(fx.id()).unwrap();
        assert!(matches!(store.open(fx.id()), Err(GitError::RepoNotFound)));

        // Delete removes the database row first, so a retry will find the
        // directory already gone. That is a success, not an error.
        store.remove(fx.id()).unwrap();
    }

    #[test]
    fn ensure_repo_path_is_idempotent_for_existing_repo() {
        let fx = FixtureRepo::simple();
        let store = Store::new(fx.root());
        let first = store.ensure_repo_path(fx.id()).unwrap();
        let second = store.ensure_repo_path(fx.id()).unwrap();
        assert_eq!(first, second);
        assert!(store.open(fx.id()).is_ok());
    }
}
