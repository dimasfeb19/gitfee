use crate::GitError;
use crate::models::RepoRef;
use crate::repo::Repo;
use std::path::PathBuf;

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Store { root: root.into() }
    }

    pub fn list_repos(&self) -> Result<Vec<RepoRef>, GitError> {
        let mut out = Vec::new();
        let owners = match std::fs::read_dir(&self.root) {
            Ok(rd) => rd,
            Err(_) => return Ok(out), // missing root => no repos
        };
        for owner_entry in owners.flatten() {
            if !owner_entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let owner = owner_entry.file_name().to_string_lossy().to_string();
            if !valid_name(&owner) {
                continue;
            }
            let repos = match std::fs::read_dir(owner_entry.path()) {
                Ok(rd) => rd,
                Err(_) => continue,
            };
            for repo_entry in repos.flatten() {
                if !repo_entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let dir = repo_entry.file_name().to_string_lossy().to_string();
                let Some(name) = dir.strip_suffix(".git") else {
                    continue;
                };
                if !valid_name(name) {
                    continue;
                }
                out.push(RepoRef { owner: owner.clone(), name: name.to_string() });
            }
        }
        out.sort_by(|a, b| (&a.owner, &a.name).cmp(&(&b.owner, &b.name)));
        Ok(out)
    }

    /// Validate owner/repo and build the `<root>/<owner>/<repo>.git` path.
    /// Does not check existence.
    fn validated_repo_path(&self, owner: &str, repo: &str) -> Result<PathBuf, GitError> {
        if !valid_name(owner) || !valid_name(repo) {
            return Err(GitError::InvalidName);
        }
        Ok(self.root.join(owner).join(format!("{repo}.git")))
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

    pub fn repo_path(&self, owner: &str, repo: &str) -> Result<PathBuf, GitError> {
        let path = self.validated_repo_path(owner, repo)?;
        if !path.is_dir() {
            return Err(GitError::RepoNotFound);
        }
        Ok(path)
    }

    /// Path to `<root>/<owner>/<repo>.git`, creating it as a bare repo if it
    /// does not exist yet. Used by authenticated push-to-create.
    pub fn ensure_repo_path(&self, owner: &str, repo: &str) -> Result<PathBuf, GitError> {
        let path = self.validated_repo_path(owner, repo)?;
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

    pub fn open(&self, owner: &str, repo: &str) -> Result<Repo, GitError> {
        let path = self.repo_path(owner, repo)?;
        let inner = git2::Repository::open_bare(&path).map_err(|_| GitError::RepoNotFound)?;
        Ok(Repo { inner, owner: owner.to_string(), name: repo.to_string() })
    }
}

fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.contains('/')
        && !s.contains('\\')
        && !s.contains('\0')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FixtureRepo;

    #[test]
    fn lists_seeded_repos_sorted() {
        let fx = FixtureRepo::simple("alice", "beta");
        // Add a second repo under the same root.
        let other = fx.root().join("alice").join("alpha.git");
        std::fs::create_dir_all(&other).unwrap();
        git2::Repository::init_bare(&other).unwrap();

        let store = Store::new(fx.root());
        let repos = store.list_repos().unwrap();

        assert_eq!(
            repos,
            vec![
                RepoRef { owner: "alice".into(), name: "alpha".into() },
                RepoRef { owner: "alice".into(), name: "beta".into() },
            ]
        );
    }

    #[test]
    fn open_missing_repo_is_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        assert!(matches!(store.open("alice", "ghost"), Err(GitError::RepoNotFound)));
    }

    #[test]
    fn open_rejects_traversal() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        assert!(matches!(store.open("..", "beta"), Err(GitError::InvalidName)));
        assert!(matches!(store.open("alice", "../x"), Err(GitError::InvalidName)));
    }

    #[test]
    fn open_existing_repo_succeeds() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        let repo = store.open("alice", "beta").unwrap();
        assert_eq!(repo.owner, "alice");
        assert_eq!(repo.name, "beta");
    }

    #[test]
    fn repo_path_returns_dir_for_existing_repo() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        let p = store.repo_path("alice", "beta").unwrap();
        assert!(p.is_dir());
        assert!(p.ends_with("beta.git"));
    }

    #[test]
    fn repo_path_missing_is_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        assert!(matches!(store.repo_path("alice", "ghost"), Err(GitError::RepoNotFound)));
    }

    #[test]
    fn repo_path_rejects_traversal() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        assert!(matches!(store.repo_path("..", "beta"), Err(GitError::InvalidName)));
        assert!(matches!(store.repo_path("alice", "../x"), Err(GitError::InvalidName)));
    }

    #[test]
    fn ensure_repo_path_creates_missing_bare_repo() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        let p = store.ensure_repo_path("alice", "gamma").unwrap();
        assert!(p.is_dir());
        assert!(p.ends_with("gamma.git"));
        // It is a real bare repo.
        let repo = git2::Repository::open_bare(&p).unwrap();
        assert!(repo.is_bare());
    }

    #[test]
    fn ensure_repo_path_is_idempotent_for_existing_repo() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        let first = store.ensure_repo_path("alice", "beta").unwrap();
        // Existing repo returns the same path without clobbering it.
        let second = store.ensure_repo_path("alice", "beta").unwrap();
        assert_eq!(first, second);
        assert!(store.open("alice", "beta").is_ok());
    }

    #[test]
    fn ensure_repo_path_rejects_traversal_without_creating() {
        let fx = FixtureRepo::simple("alice", "beta");
        let store = Store::new(fx.root());
        assert!(matches!(store.ensure_repo_path("..", "beta"), Err(GitError::InvalidName)));
        assert!(matches!(store.ensure_repo_path("alice", "../x"), Err(GitError::InvalidName)));
    }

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
}
