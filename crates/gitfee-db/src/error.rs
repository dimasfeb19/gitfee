use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("redis error: {0}")]
    Redis(#[from] redis::RedisError),
    #[error("password hashing failed")]
    Hash,
    #[error("invalid credentials")]
    BadCredentials,
    #[error("name already taken")]
    Conflict,
    #[error("not found")]
    NotFound,
    #[error("invalid name")]
    InvalidName,
    #[error("invalid ssh key")]
    InvalidKey,
    #[error("invalid role")]
    InvalidRole,
    #[error("the repo owner cannot be a collaborator")]
    OwnerIsCollaborator,
    #[error("unsupported database url")]
    UnsupportedUrl,
}
