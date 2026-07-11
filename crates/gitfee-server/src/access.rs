use crate::auth::{AuthUser, OptionalUser};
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

/// A repo the viewer may administer. The ladder below is what keeps a 403 from
/// telling a stranger that a private repo exists.
pub struct AdminRepo(pub Repo);

fn forbidden() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "error": "forbidden", "message": "you may not administer this repository" })),
    )
        .into_response()
}

impl FromRequestParts<AppState> for AdminRepo {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        let Path(params) = Path::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map_err(|_| not_found())?;
        let (Some(owner), Some(name)) = (params.get("owner"), params.get("repo")) else {
            return Err(not_found());
        };
        let found = state
            .db
            .find_repo_visible_to(owner, name, Some(user.id))
            .await
            .map_err(|_| internal())?;
        match found {
            Some((repo, access)) if access >= Access::Admin => Ok(AdminRepo(repo)),
            Some((_, access)) if access >= Access::Read => Err(forbidden()),
            _ => Err(not_found()),
        }
    }
}

/// A repo the viewer owns. Delete and transfer live behind this: they are the
/// operations an admin collaborator must not be able to perform.
pub struct OwnerRepo(pub Repo);

fn not_owner() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "error": "forbidden", "message": "only the owner may do this" })),
    )
        .into_response()
}

impl FromRequestParts<AppState> for OwnerRepo {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        let Path(params) = Path::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map_err(|_| not_found())?;
        let (Some(owner), Some(name)) = (params.get("owner"), params.get("repo")) else {
            return Err(not_found());
        };
        let found = state
            .db
            .find_repo_visible_to(owner, name, Some(user.id))
            .await
            .map_err(|_| internal())?;
        match found {
            Some((repo, access)) if access >= Access::Owner => Ok(OwnerRepo(repo)),
            // Read comes first: someone who cannot read it gets the same answer
            // as someone asking about a repo that does not exist.
            Some((_, access)) if access >= Access::Read => Err(not_owner()),
            _ => Err(not_found()),
        }
    }
}
