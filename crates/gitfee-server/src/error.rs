use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use gitfee_git::GitError;
use serde_json::json;

pub struct ApiError(pub GitError);

impl From<GitError> for ApiError {
    fn from(e: GitError) -> Self {
        ApiError(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, slug) = match self.0 {
            GitError::RepoNotFound => (StatusCode::NOT_FOUND, "repo_not_found"),
            GitError::RefNotFound => (StatusCode::NOT_FOUND, "ref_not_found"),
            GitError::PathNotFound => (StatusCode::NOT_FOUND, "path_not_found"),
            GitError::InvalidName => (StatusCode::NOT_FOUND, "invalid_name"),
            GitError::Conflict => (StatusCode::CONFLICT, "conflict"),
            GitError::Io(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
            GitError::Git(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        };
        let body = Json(json!({ "error": slug, "message": self.0.to_string() }));
        (status, body).into_response()
    }
}
