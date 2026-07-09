use crate::access::AdminRepo;
use crate::handlers::AppState;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::{get, put}};
use gitfee_db::{Access, DbError};
use serde::Deserialize;
use serde_json::json;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/repos/{owner}/{repo}/collaborators", get(list))
        .route(
            "/api/repos/{owner}/{repo}/collaborators/{username}",
            put(upsert).delete(remove),
        )
}

#[derive(Deserialize)]
struct RoleReq {
    role: String,
}

fn err(code: StatusCode, slug: &str) -> Response {
    (code, Json(json!({ "error": slug }))).into_response()
}

async fn list(State(state): State<AppState>, AdminRepo(repo): AdminRepo) -> Response {
    match state.db.list_collaborators(repo.id).await {
        Ok(rows) => {
            let out: Vec<_> = rows
                .iter()
                .map(|c| json!({ "username": c.username, "role": c.role.as_role_str() }))
                .collect();
            (StatusCode::OK, Json(out)).into_response()
        }
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn upsert(
    State(state): State<AppState>,
    AdminRepo(repo): AdminRepo,
    Path((_owner, _repo, username)): Path<(String, String, String)>,
    body: Result<Json<RoleReq>, JsonRejection>,
) -> Response {
    let Ok(Json(req)) = body else {
        return err(StatusCode::BAD_REQUEST, "invalid_body");
    };
    let Some(role) = Access::from_role_str(&req.role) else {
        return err(StatusCode::BAD_REQUEST, "invalid_role");
    };
    let user = match state.db.find_user_by_name(&username).await {
        Ok(Some(u)) => u,
        Ok(None) => return err(StatusCode::NOT_FOUND, "user_not_found"),
        Err(_) => return err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    match state.db.upsert_collaborator(&repo, user.id, role).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(DbError::OwnerIsCollaborator) => err(StatusCode::BAD_REQUEST, "owner_is_collaborator"),
        Err(DbError::InvalidRole) => err(StatusCode::BAD_REQUEST, "invalid_role"),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn remove(
    State(state): State<AppState>,
    AdminRepo(repo): AdminRepo,
    Path((_owner, _repo, username)): Path<(String, String, String)>,
) -> Response {
    match state.db.find_user_by_name(&username).await {
        // Removing someone who was never a collaborator is a no-op.
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Ok(Some(u)) => match state.db.remove_collaborator(repo.id, u.id).await {
            Ok(()) => StatusCode::NO_CONTENT.into_response(),
            Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        },
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

#[cfg(test)]
mod tests {
    use crate::git_http::PushConfig;
    use crate::handlers::{router, test_app_state};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::response::Response;
    use gitfee_db::{Access, Db, SessionStore, SqlSessions};
    use gitfee_git::Store;
    use http_body_util::BodyExt;
    use std::sync::Arc;
    use tempfile::TempDir;
    use tower::ServiceExt;

    async fn collab_fixture() -> (axum::Router, Arc<Db>, TempDir) {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let db = state.db.clone();
        (router(state), db, tmp)
    }

    async fn session_for(db: &Arc<Db>, user_id: i64) -> String {
        SqlSessions::new(db).create(user_id, 3600).await.unwrap()
    }

    async fn put_role(
        app: &axum::Router,
        token: &str,
        owner: &str,
        repo: &str,
        username: &str,
        role: &str,
    ) -> Response {
        let uri = format!("/api/repos/{owner}/{repo}/collaborators/{username}");
        let body = serde_json::json!({ "role": role });
        app.clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(uri)
                    .header("authorization", format!("Bearer {token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn delete_role(
        app: &axum::Router,
        token: &str,
        owner: &str,
        repo: &str,
        username: &str,
    ) -> Response {
        let uri = format!("/api/repos/{owner}/{repo}/collaborators/{username}");
        app.clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(uri)
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn get_roster(
        app: &axum::Router,
        token: &str,
        owner: &str,
        repo: &str,
    ) -> (StatusCode, serde_json::Value) {
        let uri = format!("/api/repos/{owner}/{repo}/collaborators");
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, json)
    }

    #[tokio::test]
    async fn owner_can_grant_list_and_revoke() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "private").await.unwrap();
        let session = session_for(&db, alice.id).await;

        let res = put_role(&app, &session, "alice", "site", "bob", "write").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        let (status, body) = get_roster(&app, &session, "alice", "site").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::json!([{ "username": "bob", "role": "write" }]));

        let res = delete_role(&app, &session, "alice", "site", "bob").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        let (_, body) = get_roster(&app, &session, "alice", "site").await;
        assert_eq!(body, serde_json::json!([]));

        // Removing an absent collaborator is a no-op, not an error.
        let res = delete_role(&app, &session, "alice", "site", "bob").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        let _ = bob;
    }

    #[tokio::test]
    async fn admin_collaborator_can_manage_the_roster() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Admin).await.unwrap();

        let session = session_for(&db, bob.id).await;
        let res = put_role(&app, &session, "alice", "site", "carol", "read").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn write_collaborator_cannot_manage_the_roster() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Write).await.unwrap();

        let session = session_for(&db, bob.id).await;
        let res = put_role(&app, &session, "alice", "site", "carol", "read").await;
        // He can already see the repo, so its existence is not a secret.
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn stranger_sees_a_private_roster_as_missing() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "private").await.unwrap();

        let session = session_for(&db, bob.id).await;
        let (existing, _) = get_roster(&app, &session, "alice", "site").await;
        let (missing, _) = get_roster(&app, &session, "alice", "ghost").await;
        assert_eq!(existing, StatusCode::NOT_FOUND);
        assert_eq!(missing, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn owner_cannot_be_added_as_a_collaborator() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "private").await.unwrap();
        let session = session_for(&db, alice.id).await;

        let res = put_role(&app, &session, "alice", "site", "alice", "read").await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn unknown_user_and_bad_role_are_rejected() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "private").await.unwrap();
        let session = session_for(&db, alice.id).await;

        let res = put_role(&app, &session, "alice", "site", "nobody", "read").await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let res = put_role(&app, &session, "alice", "site", "bob", "superuser").await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_pat_cannot_administer_the_roster() {
        let (app, db, _tmp) = collab_fixture().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "site", "private").await.unwrap();
        // A PAT pushes; it must not be able to widen its own blast radius by
        // granting itself, or anyone, a role.
        let pat = db.create_token(alice.id, "laptop").await.unwrap().0;

        let res = put_role(&app, &pat, "alice", "site", "bob", "admin").await;
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }
}
