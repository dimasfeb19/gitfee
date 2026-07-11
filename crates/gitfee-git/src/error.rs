use std::fmt;

#[derive(Debug)]
pub enum GitError {
    RepoNotFound,
    RefNotFound,
    PathNotFound,
    InvalidName,
    Conflict,
    Io(std::io::Error),
    Git(git2::Error),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::RepoNotFound => write!(f, "repository not found"),
            GitError::RefNotFound => write!(f, "reference not found"),
            GitError::PathNotFound => write!(f, "path not found"),
            GitError::InvalidName => write!(f, "invalid name"),
            GitError::Conflict => write!(f, "conflicting change"),
            GitError::Io(e) => write!(f, "io error: {e}"),
            GitError::Git(e) => write!(f, "git error: {e}"),
        }
    }
}

impl std::error::Error for GitError {}

impl From<git2::Error> for GitError {
    fn from(e: git2::Error) -> Self {
        GitError::Git(e)
    }
}

impl From<std::io::Error> for GitError {
    fn from(e: std::io::Error) -> Self {
        GitError::Io(e)
    }
}
