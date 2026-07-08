use crate::GitError;
use crate::models::{
    BlobContent, CommitDetail, DiffHunk, DiffLine, DiffLineKind, DiffStatus, EntryKind, FileDiff,
    RepoSummary, TreeEntry,
};
use crate::models::CommitInfo;

pub const MAX_BLOB_BYTES: u64 = 1_000_000;

pub struct Repo {
    pub(crate) inner: git2::Repository,
    pub(crate) owner: String,
    pub(crate) name: String,
}

impl Repo {
    pub fn summary(&self) -> Result<RepoSummary, GitError> {
        let default_branch = match self.inner.head() {
            Ok(head) => head.shorthand().map(|s| s.to_string()),
            Err(_) => None, // unborn HEAD / empty repo
        };

        let mut branches = Vec::new();
        for b in self.inner.branches(Some(git2::BranchType::Local))? {
            let (branch, _) = b?;
            if let Some(name) = branch.name()? {
                branches.push(name.to_string());
            }
        }
        branches.sort();

        let mut tags = Vec::new();
        for t in self.inner.tag_names(None)?.iter().flatten() {
            tags.push(t.to_string());
        }
        tags.sort();

        Ok(RepoSummary {
            owner: self.owner.clone(),
            name: self.name.clone(),
            default_branch,
            branches,
            tags,
        })
    }

    fn resolve_tree(&self, r#ref: &str) -> Result<git2::Tree<'_>, GitError> {
        let obj = self
            .inner
            .revparse_single(r#ref)
            .map_err(|_| GitError::RefNotFound)?;
        let commit = obj.peel_to_commit().map_err(|_| GitError::RefNotFound)?;
        Ok(commit.tree()?)
    }

    pub fn tree(&self, r#ref: &str, path: &str) -> Result<Vec<TreeEntry>, GitError> {
        let root = self.resolve_tree(r#ref)?;

        // Descend to the requested subtree.
        let subtree = if path.is_empty() {
            root
        } else {
            let entry = root
                .get_path(std::path::Path::new(path))
                .map_err(|_| GitError::PathNotFound)?;
            let obj = entry.to_object(&self.inner)?;
            obj.peel_to_tree().map_err(|_| GitError::PathNotFound)?
        };

        let mut out = Vec::new();
        for entry in subtree.iter() {
            let name = entry.name().unwrap_or("").to_string();
            let kind = match entry.kind() {
                Some(git2::ObjectType::Tree) => EntryKind::Tree,
                _ => EntryKind::Blob,
            };
            let size = if kind == EntryKind::Blob {
                entry
                    .to_object(&self.inner)
                    .ok()
                    .and_then(|o| o.into_blob().ok().map(|b| b.size() as u64))
                    .unwrap_or(0)
            } else {
                0
            };
            out.push(TreeEntry { name, kind, size });
        }

        out.sort_by(|a, b| match (&a.kind, &b.kind) {
            (EntryKind::Tree, EntryKind::Blob) => std::cmp::Ordering::Less,
            (EntryKind::Blob, EntryKind::Tree) => std::cmp::Ordering::Greater,
            _ => a.name.cmp(&b.name),
        });
        Ok(out)
    }

    pub fn blob(&self, r#ref: &str, path: &str) -> Result<BlobContent, GitError> {
        let tree = self.resolve_tree(r#ref)?;
        let entry = tree
            .get_path(std::path::Path::new(path))
            .map_err(|_| GitError::PathNotFound)?;
        let obj = entry.to_object(&self.inner)?;
        let blob = obj.into_blob().map_err(|_| GitError::PathNotFound)?;

        let size = blob.size() as u64;
        let is_binary = blob.is_binary();
        let is_truncated = size > MAX_BLOB_BYTES;
        let content = if is_binary || is_truncated {
            String::new()
        } else {
            String::from_utf8_lossy(blob.content()).into_owned()
        };

        Ok(BlobContent { size, is_binary, is_truncated, sha: blob.id().to_string(), content })
    }

    pub fn commits(
        &self,
        r#ref: &str,
        page: usize,
        per_page: usize,
    ) -> Result<Vec<CommitInfo>, GitError> {
        let obj = self
            .inner
            .revparse_single(r#ref)
            .map_err(|_| GitError::RefNotFound)?;
        let start = obj.peel_to_commit().map_err(|_| GitError::RefNotFound)?;

        let mut walk = self.inner.revwalk()?;
        walk.push(start.id())?;
        walk.set_sorting(git2::Sort::TIME)?;

        let skip = page.saturating_sub(1) * per_page;
        let mut out = Vec::new();
        for oid in walk.skip(skip).take(per_page) {
            let oid = oid?;
            let commit = self.inner.find_commit(oid)?;
            let author = commit.author();
            out.push(CommitInfo {
                sha: oid.to_string(),
                message: commit.message().unwrap_or("").to_string(),
                author_name: author.name().unwrap_or("").to_string(),
                author_email: author.email().unwrap_or("").to_string(),
                date: rfc3339(commit.author().when()),
            });
        }
        Ok(out)
    }

    pub fn commit_detail(&self, sha: &str) -> Result<CommitDetail, GitError> {
        let obj = self
            .inner
            .revparse_single(sha)
            .map_err(|_| GitError::RefNotFound)?;
        let commit = obj.peel_to_commit().map_err(|_| GitError::RefNotFound)?;

        let parents: Vec<String> = commit.parent_ids().map(|o| o.to_string()).collect();
        let new_tree = commit.tree()?;
        let old_tree = match commit.parent(0) {
            Ok(p) => Some(p.tree()?),
            Err(_) => None,
        };

        let mut diff =
            self.inner
                .diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), None)?;
        // Detect renames so a moved file shows as one Renamed entry.
        let _ = diff.find_similar(None);

        let mut files = Vec::new();
        let mut total_add = 0usize;
        let mut total_del = 0usize;

        for i in 0..diff.deltas().len() {
            let delta = diff.get_delta(i).ok_or(GitError::RefNotFound)?;
            let status = match delta.status() {
                git2::Delta::Added => DiffStatus::Added,
                git2::Delta::Deleted => DiffStatus::Deleted,
                git2::Delta::Renamed => DiffStatus::Renamed,
                _ => DiffStatus::Modified,
            };
            let new_path = delta
                .new_file()
                .path()
                .map(|p| p.to_string_lossy().into_owned());
            let old_path = delta
                .old_file()
                .path()
                .map(|p| p.to_string_lossy().into_owned());
            let path = new_path.clone().or_else(|| old_path.clone()).unwrap_or_default();
            let old_path_field = if matches!(status, DiffStatus::Renamed) {
                old_path
            } else {
                None
            };
            let is_binary = delta.flags().is_binary();

            let mut hunks_out = Vec::new();
            let mut file_add = 0usize;
            let mut file_del = 0usize;

            if !is_binary && let Ok(Some(patch)) = git2::Patch::from_diff(&diff, i) {
                for h in 0..patch.num_hunks() {
                    let (hunk, _n) = patch.hunk(h)?;
                    let header = String::from_utf8_lossy(hunk.header()).trim_end().to_string();
                    let mut lines_out = Vec::new();
                    for l in 0..patch.num_lines_in_hunk(h)? {
                        let line = patch.line_in_hunk(h, l)?;
                        let kind = match line.origin() {
                            '+' => DiffLineKind::Addition,
                            '-' => DiffLineKind::Deletion,
                            _ => DiffLineKind::Context,
                        };
                        match kind {
                            DiffLineKind::Addition => file_add += 1,
                            DiffLineKind::Deletion => file_del += 1,
                            DiffLineKind::Context => {}
                        }
                        let raw = String::from_utf8_lossy(line.content());
                        let content = raw.strip_suffix('\n').unwrap_or(&raw).to_string();
                        lines_out.push(DiffLine {
                            kind,
                            old_lineno: line.old_lineno(),
                            new_lineno: line.new_lineno(),
                            content,
                        });
                    }
                    hunks_out.push(DiffHunk { header, lines: lines_out });
                }
            }

            total_add += file_add;
            total_del += file_del;
            files.push(FileDiff {
                path,
                old_path: old_path_field,
                status,
                additions: file_add,
                deletions: file_del,
                is_binary,
                hunks: hunks_out,
            });
        }

        let author = commit.author();
        Ok(CommitDetail {
            sha: commit.id().to_string(),
            message: commit.message().unwrap_or("").to_string(),
            author_name: author.name().unwrap_or("").to_string(),
            author_email: author.email().unwrap_or("").to_string(),
            date: rfc3339(author.when()),
            parents,
            additions: total_add,
            deletions: total_del,
            files,
        })
    }

    /// Commit a single file (create, update, or rename) to `branch` and return
    /// the new commit sha. `from_path`/`base_sha` are set for edits (verified
    /// against the current blob); both None means create (rejected if the path
    /// already exists). If the branch has no commits yet, this is the initial
    /// commit.
    #[allow(clippy::too_many_arguments)]
    pub fn commit_file(
        &self,
        branch: &str,
        target_path: &str,
        from_path: Option<&str>,
        content: &[u8],
        base_sha: Option<&str>,
        message: &str,
        author_name: &str,
        author_email: &str,
    ) -> Result<String, GitError> {
        if !valid_path(target_path) {
            return Err(GitError::InvalidName);
        }
        if let Some(fp) = from_path
            && !valid_path(fp)
        {
            return Err(GitError::InvalidName);
        }
        let repo = &self.inner;
        let ref_name = format!("refs/heads/{branch}");

        let parent = match repo.find_reference(&ref_name) {
            Ok(r) => Some(r.peel_to_commit()?),
            Err(e) if e.code() == git2::ErrorCode::NotFound => None,
            Err(e) => return Err(GitError::from(e)),
        };
        let base_tree = match &parent {
            Some(c) => Some(c.tree()?),
            None => None,
        };

        match (from_path, base_sha) {
            (Some(fp), Some(expected)) => {
                let tree = base_tree.as_ref().ok_or(GitError::PathNotFound)?;
                let entry = tree
                    .get_path(std::path::Path::new(fp))
                    .map_err(|_| GitError::PathNotFound)?;
                if entry.id().to_string() != expected {
                    return Err(GitError::Conflict);
                }
                if target_path != fp && tree.get_path(std::path::Path::new(target_path)).is_ok() {
                    return Err(GitError::Conflict);
                }
            }
            (None, None) => {
                if let Some(tree) = base_tree.as_ref()
                    && tree.get_path(std::path::Path::new(target_path)).is_ok()
                {
                    return Err(GitError::Conflict);
                }
            }
            _ => return Err(GitError::InvalidName),
        }

        let mut index = repo.index()?;
        index.clear()?;
        if let Some(tree) = &base_tree {
            index.read_tree(tree)?;
        }
        let entry = git2::IndexEntry {
            ctime: git2::IndexTime::new(0, 0),
            mtime: git2::IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: 0o100644,
            uid: 0,
            gid: 0,
            file_size: content.len() as u32,
            id: git2::Oid::zero(),
            flags: 0,
            flags_extended: 0,
            path: target_path.as_bytes().to_vec(),
        };
        index.add_frombuffer(&entry, content)?;
        if let Some(fp) = from_path
            && fp != target_path
        {
            index.remove_path(std::path::Path::new(fp))?;
        }
        let tree = repo.find_tree(index.write_tree_to(repo)?)?;

        let sig = git2::Signature::now(author_name, author_email)?;
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        // Last-writer-wins: the ref update is not a compare-and-swap against the
        // tip. The base_sha check above guards a stale editor over time, not two
        // concurrent in-flight commits.
        let oid = repo.commit(Some(&ref_name), &sig, &sig, message, &tree, &parents)?;
        Ok(oid.to_string())
    }
}

/// Format a git time (seconds since epoch + minutes offset) as an RFC 3339 string
/// without pulling in a datetime crate.
fn rfc3339(time: git2::Time) -> String {
    let secs = time.seconds();
    let offset_min = time.offset_minutes();
    let local = secs + (offset_min as i64) * 60;

    // Civil-from-days algorithm (Howard Hinnant), valid for the Gregorian calendar.
    let days = local.div_euclid(86_400);
    let rem = local.rem_euclid(86_400);
    let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    let sign = if offset_min < 0 { '-' } else { '+' };
    let off_abs = offset_min.abs();
    format!(
        "{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}{sign}{:02}:{:02}",
        off_abs / 60,
        off_abs % 60
    )
}

/// A repo-relative file path is valid if it is non-empty, not absolute, and has
/// no empty, `.`, or `..` segments.
fn valid_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\0')
        && p.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

#[cfg(test)]
mod tests {
    use crate::Repo;
    use crate::store::Store;
    use crate::testutil::FixtureRepo;

    #[test]
    fn summary_reports_default_branch() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let s = repo.summary().unwrap();
        assert_eq!(s.owner, "alice");
        assert_eq!(s.name, "beta");
        assert_eq!(s.default_branch.as_deref(), Some("main"));
        assert_eq!(s.branches, vec!["main".to_string()]);
        assert!(s.tags.is_empty());
    }

    use crate::models::EntryKind;

    #[test]
    fn tree_lists_root_dirs_first() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let entries = repo.tree("main", "").unwrap();
        let names: Vec<_> = entries.iter().map(|e| (e.name.as_str(), &e.kind)).collect();
        assert_eq!(
            names,
            vec![("src", &EntryKind::Tree), ("README.md", &EntryKind::Blob)]
        );
        let readme = entries.iter().find(|e| e.name == "README.md").unwrap();
        assert_eq!(readme.size, 8); // "# hello\n"
    }

    #[test]
    fn tree_lists_subdir() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let entries = repo.tree("main", "src").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "main.rs");
        assert_eq!(entries[0].kind, EntryKind::Blob);
    }

    #[test]
    fn tree_unknown_ref_is_ref_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        assert!(matches!(repo.tree("nope", ""), Err(crate::GitError::RefNotFound)));
    }

    #[test]
    fn tree_unknown_path_is_path_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        assert!(matches!(repo.tree("main", "nope"), Err(crate::GitError::PathNotFound)));
    }

    #[test]
    fn blob_reads_text_file() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let blob = repo.blob("main", "README.md").unwrap();
        assert_eq!(blob.content, "# hello\n");
        assert_eq!(blob.size, 8);
        assert!(!blob.is_binary);
        assert!(!blob.is_truncated);
    }

    #[test]
    fn blob_missing_path_is_path_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        assert!(matches!(repo.blob("main", "nope.txt"), Err(crate::GitError::PathNotFound)));
    }

    #[test]
    fn blob_on_directory_is_path_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        assert!(matches!(repo.blob("main", "src"), Err(crate::GitError::PathNotFound)));
    }

    #[test]
    fn commits_returns_history() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let commits = repo.commits("main", 1, 10).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].message, "initial commit");
        assert_eq!(commits[0].author_name, "Test User");
        assert_eq!(commits[0].author_email, "test@example.com");
        assert_eq!(commits[0].sha.len(), 40);
        // 1_700_000_000 unix == 2023-11-14T22:13:20+00:00
        assert!(commits[0].date.starts_with("2023-11-14T22:13:20"));
    }

    #[test]
    fn commits_unknown_ref_is_ref_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        assert!(matches!(repo.commits("nope", 1, 10), Err(crate::GitError::RefNotFound)));
    }

    /// Build a bare repo at `<root>/<owner>/<name>.git` with one commit on `main`
    /// containing a single file `file_name` whose blob content is `content`.
    fn repo_with_single_blob(
        root: &std::path::Path,
        owner: &str,
        name: &str,
        file_name: &str,
        content: &[u8],
    ) {
        let repo_path = root.join(owner).join(format!("{name}.git"));
        std::fs::create_dir_all(&repo_path).unwrap();

        let repo = git2::Repository::init_bare(&repo_path).unwrap();
        repo.set_head("refs/heads/main").unwrap();

        let sig = git2::Signature::new(
            "Test User",
            "test@example.com",
            &git2::Time::new(1_700_000_000, 0),
        )
        .unwrap();

        let blob = repo.blob(content).unwrap();
        let mut root_builder = repo.treebuilder(None).unwrap();
        root_builder
            .insert(file_name, blob, git2::FileMode::Blob.into())
            .unwrap();
        let tree_oid = root_builder.write().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();

        repo.commit(Some("refs/heads/main"), &sig, &sig, "initial commit", &tree, &[])
            .unwrap();
    }

    #[test]
    fn blob_binary_is_flagged() {
        let tmp = tempfile::TempDir::new().unwrap();
        repo_with_single_blob(tmp.path(), "alice", "beta", "bin.dat", b"\x00\x01\x02binary");
        let repo = Store::new(tmp.path()).open("alice", "beta").unwrap();
        let blob = repo.blob("main", "bin.dat").unwrap();
        assert!(blob.is_binary);
        assert!(blob.content.is_empty());
    }

    #[test]
    fn blob_oversized_is_truncated() {
        let tmp = tempfile::TempDir::new().unwrap();
        let big = vec![b'a'; (super::MAX_BLOB_BYTES as usize) + 1];
        repo_with_single_blob(tmp.path(), "alice", "beta", "big.txt", &big);
        let repo = Store::new(tmp.path()).open("alice", "beta").unwrap();
        let blob = repo.blob("main", "big.txt").unwrap();
        assert!(blob.is_truncated);
        assert!(blob.content.is_empty());
        assert_eq!(blob.size, super::MAX_BLOB_BYTES + 1);
    }

    #[test]
    fn blob_includes_its_object_sha() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let b = repo.blob("main", "README.md").unwrap();
        // 40 hex chars for a sha-1 object id, and it round-trips as a real oid.
        assert_eq!(b.sha.len(), 40);
        assert!(git2::Oid::from_str(&b.sha).is_ok());
    }

    /// Build `<root>/<owner>/<name>.git` with two commits on main:
    /// c1 adds README.md; c2 modifies README.md and adds src/main.rs.
    /// Returns (c1_sha, c2_sha).
    fn repo_with_two_commits(
        root: &std::path::Path,
        owner: &str,
        name: &str,
    ) -> (String, String) {
        let repo_path = root.join(owner).join(format!("{name}.git"));
        std::fs::create_dir_all(&repo_path).unwrap();
        let repo = git2::Repository::init_bare(&repo_path).unwrap();
        repo.set_head("refs/heads/main").unwrap();
        let sig =
            git2::Signature::new("Test User", "test@example.com", &git2::Time::new(1_700_000_000, 0))
                .unwrap();

        // c1: README.md = "hello\n"
        let b1 = repo.blob(b"hello\n").unwrap();
        let mut tb1 = repo.treebuilder(None).unwrap();
        tb1.insert("README.md", b1, git2::FileMode::Blob.into()).unwrap();
        let t1 = repo.find_tree(tb1.write().unwrap()).unwrap();
        let c1 = repo
            .commit(Some("refs/heads/main"), &sig, &sig, "add readme", &t1, &[])
            .unwrap();
        let c1_commit = repo.find_commit(c1).unwrap();

        // c2: README.md = "hello\nworld\n"; src/main.rs = "fn main() {}\n"
        let b2 = repo.blob(b"hello\nworld\n").unwrap();
        let bmain = repo.blob(b"fn main() {}\n").unwrap();
        let mut srctb = repo.treebuilder(None).unwrap();
        srctb.insert("main.rs", bmain, git2::FileMode::Blob.into()).unwrap();
        let srctree = srctb.write().unwrap();
        let mut tb2 = repo.treebuilder(None).unwrap();
        tb2.insert("README.md", b2, git2::FileMode::Blob.into()).unwrap();
        tb2.insert("src", srctree, git2::FileMode::Tree.into()).unwrap();
        let t2 = repo.find_tree(tb2.write().unwrap()).unwrap();
        let c2 = repo
            .commit(Some("refs/heads/main"), &sig, &sig, "grow", &t2, &[&c1_commit])
            .unwrap();

        (c1.to_string(), c2.to_string())
    }

    #[test]
    fn commit_detail_root_commit_diffs_against_empty_tree() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (c1, _c2) = repo_with_two_commits(tmp.path(), "alice", "beta");
        let repo = Store::new(tmp.path()).open("alice", "beta").unwrap();
        let d = repo.commit_detail(&c1).unwrap();
        assert_eq!(d.message, "add readme");
        assert!(d.parents.is_empty());
        assert_eq!(d.files.len(), 1);
        assert_eq!(d.files[0].path, "README.md");
        assert_eq!(d.files[0].status, crate::DiffStatus::Added);
        assert_eq!(d.files[0].additions, 1);
        assert_eq!(d.additions, 1);
        assert_eq!(d.deletions, 0);
    }

    #[test]
    fn commit_detail_modify_and_add() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (c1, c2) = repo_with_two_commits(tmp.path(), "alice", "beta");
        let repo = Store::new(tmp.path()).open("alice", "beta").unwrap();
        let d = repo.commit_detail(&c2).unwrap();
        assert_eq!(d.parents, vec![c1]);
        let paths: Vec<_> = d.files.iter().map(|f| f.path.as_str()).collect();
        assert!(paths.contains(&"README.md"));
        assert!(paths.contains(&"src/main.rs"));
        // README grew by one line ("world"); src/main.rs added.
        assert!(d.additions >= 2);
        let readme = d.files.iter().find(|f| f.path == "README.md").unwrap();
        assert_eq!(readme.status, crate::DiffStatus::Modified);
        assert!(readme.hunks.iter().any(|h| h.lines.iter().any(|l| l.content == "world")));
    }

    #[test]
    fn commit_detail_short_sha_and_unknown() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (_c1, c2) = repo_with_two_commits(tmp.path(), "alice", "beta");
        let repo = Store::new(tmp.path()).open("alice", "beta").unwrap();
        // short sha resolves
        assert!(repo.commit_detail(&c2[..8]).is_ok());
        // unknown sha
        assert!(matches!(
            repo.commit_detail("deadbeef"),
            Err(crate::GitError::RefNotFound)
        ));
    }

    fn head_tree_blob(repo: &Repo, path: &str) -> String {
        repo.blob("main", path).unwrap().sha
    }

    #[test]
    fn commit_file_updates_existing_file() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let base = head_tree_blob(&repo, "README.md");
        let sha = repo
            .commit_file("main", "README.md", Some("README.md"), b"# changed\n", Some(&base), "update readme", "T", "t@e")
            .unwrap();
        assert_eq!(git2::Oid::from_str(&sha).unwrap().to_string(), sha);
        assert_eq!(repo.blob("main", "README.md").unwrap().content, "# changed\n");
    }

    #[test]
    fn commit_file_creates_new_nested_file() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        repo.commit_file("main", "docs/guide.md", None, b"hi\n", None, "add guide", "T", "t@e").unwrap();
        assert_eq!(repo.blob("main", "docs/guide.md").unwrap().content, "hi\n");
    }

    #[test]
    fn commit_file_new_over_existing_path_conflicts() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let r = repo.commit_file("main", "README.md", None, b"x", None, "m", "T", "t@e");
        assert!(matches!(r, Err(crate::GitError::Conflict)));
    }

    #[test]
    fn commit_file_edit_with_stale_sha_conflicts() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let r = repo.commit_file("main", "README.md", Some("README.md"), b"x", Some("0000000000000000000000000000000000000000"), "m", "T", "t@e");
        assert!(matches!(r, Err(crate::GitError::Conflict)));
    }

    #[test]
    fn commit_file_edit_missing_file_is_not_found() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let r = repo.commit_file("main", "nope.txt", Some("nope.txt"), b"x", Some("0000000000000000000000000000000000000000"), "m", "T", "t@e");
        assert!(matches!(r, Err(crate::GitError::PathNotFound)));
    }

    #[test]
    fn commit_file_renames_file() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let base = head_tree_blob(&repo, "src/main.rs");
        repo.commit_file("main", "src/app.rs", Some("src/main.rs"), b"fn main() {}\n", Some(&base), "rename", "T", "t@e").unwrap();
        assert!(repo.blob("main", "src/app.rs").is_ok());
        assert!(matches!(repo.blob("main", "src/main.rs"), Err(crate::GitError::PathNotFound)));
    }

    #[test]
    fn commit_file_rename_onto_existing_conflicts() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        let base = repo.blob("main", "src/main.rs").unwrap().sha;
        // renaming src/main.rs onto the existing README.md must not clobber it
        let r = repo.commit_file("main", "README.md", Some("src/main.rs"), b"x", Some(&base), "m", "T", "t@e");
        assert!(matches!(r, Err(crate::GitError::Conflict)));
        // the original file is untouched
        assert!(repo.blob("main", "src/main.rs").is_ok());
    }

    #[test]
    fn commit_file_initial_commit_on_empty_branch() {
        // A bare repo with no commits at all: first file creates the initial commit.
        let root = tempfile::TempDir::new().unwrap();
        let rp = root.path().join("alice").join("empty.git");
        std::fs::create_dir_all(&rp).unwrap();
        git2::Repository::init_bare(&rp).unwrap();
        let repo = Store::new(root.path()).open("alice", "empty").unwrap();
        repo.commit_file("main", "first.txt", None, b"one\n", None, "first", "T", "t@e").unwrap();
        assert_eq!(repo.blob("main", "first.txt").unwrap().content, "one\n");
    }

    #[test]
    fn commit_file_rejects_bad_path() {
        let fx = FixtureRepo::simple("alice", "beta");
        let repo = Store::new(fx.root()).open("alice", "beta").unwrap();
        for bad in ["", "/abs.txt", "../esc.txt", "a/../b.txt"] {
            assert!(matches!(
                repo.commit_file("main", bad, None, b"x", None, "m", "T", "t@e"),
                Err(crate::GitError::InvalidName)
            ));
        }
    }
}
