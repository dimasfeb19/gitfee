use crate::auth::OptionalUser;
use crate::handlers::AppState;
use axum::Json;
use axum::extract::{FromRequestParts, Path};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use gitfee_db::{Access, Repo};
use serde_json::json;
use std::collections::HashMap;

/// A repo the viewer is allowed to read, together with the level they hold.
/// Denial and absence are the same response.
pub struct ReadableRepo {
    pub repo: Repo,
    pub access: Access,
}

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": "repo_not_found", "message": "repository not found" })),
    )
        .into_response()
}

fn internal() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": "internal" })),
    )
        .into_response()
}

impl FromRequestParts<AppState> for ReadableRepo {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let OptionalUser(viewer) = OptionalUser::from_request_parts(parts, state).await?;
        let Path(params) = Path::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map_err(|_| not_found())?;
        let (Some(owner), Some(name)) = (params.get("owner"), params.get("repo")) else {
            return Err(not_found());
        };
        let (repo, access) = state
            .db
            .find_repo_visible_to(owner, name, viewer.map(|u| u.id))
            .await
            .map_err(|_| internal())?
            .ok_or_else(not_found)?;
        if access < Access::Read {
            return Err(not_found());
        }
        Ok(ReadableRepo { repo, access })
    }
}
