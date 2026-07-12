use crate::access::OwnerRepo;
use crate::auth::AuthUser;
use crate::handlers::AppState;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::{delete, get, post}};
use gitfee_db::DbError;
use serde::Deserialize;
use serde_json::json;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/repos/{owner}/{repo}/transfer",
            post(propose).delete(cancel).get(pending),
        )
        .route("/api/transfers", get(inbox))
        .route("/api/transfers/{repo_id}/accept", post(accept))
        .route("/api/transfers/{repo_id}", delete(decline))
}

#[derive(Deserialize)]
struct ToReq {
    to: String,
}

fn err(code: StatusCode, slug: &str) -> Response {
    (code, Json(json!({ "error": slug }))).into_response()
}

async fn propose(
    State(state): State<AppState>,
    OwnerRepo(repo): OwnerRepo,
    body: Result<Json<ToReq>, JsonRejection>,
) -> Response {
    let Ok(Json(req)) = body else {
        return err(StatusCode::BAD_REQUEST, "invalid_body");
    };
    let to = match state.db.find_user_by_name(&req.to).await {
        Ok(Some(u)) => u,
        Ok(None) => return err(StatusCode::NOT_FOUND, "user_not_found"),
        Err(_) => return err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    if to.id == repo.owner_id {
        return err(StatusCode::BAD_REQUEST, "already_the_owner");
    }
    match state.db.propose_transfer(&repo, to.id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        // The recipient vanished between find_user_by_name and here.
        Err(DbError::NotFound) => err(StatusCode::NOT_FOUND, "user_not_found"),
        // The only Conflict propose_transfer raises is a self-transfer, which
        // the check above already caught. A name collision no longer reaches
        // here at all: it belongs to accept, where the person who learns of it
        // is the one who can rename.
        Err(DbError::Conflict) => err(StatusCode::BAD_REQUEST, "already_the_owner"),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn cancel(State(state): State<AppState>, OwnerRepo(repo): OwnerRepo) -> Response {
    // Cancelling an offer that is not there is a no-op, like removing a
    // collaborator who was never one.
    match state.db.cancel_transfer(repo.id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

/// Who this repo is currently offered to, for the owner's benefit. `null` when
/// there is no offer standing.
async fn pending(State(state): State<AppState>, OwnerRepo(repo): OwnerRepo) -> Response {
    let to = match state.db.find_transfer(repo.id).await {
        Ok(Some(id)) => id,
        Ok(None) => return (StatusCode::OK, Json(serde_json::Value::Null)).into_response(),
        Err(_) => return err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    match state.db.find_user(to).await {
        Ok(Some(u)) => (StatusCode::OK, Json(json!({ "to": u.username }))).into_response(),
        // The recipient's account is gone, so the offer can never be accepted.
        // Report it as absent rather than inventing a name for it.
        Ok(None) => (StatusCode::OK, Json(serde_json::Value::Null)).into_response(),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn inbox(State(state): State<AppState>, AuthUser(user): AuthUser) -> Response {
    match state.db.list_transfers_to(user.id).await {
        Ok(rows) => {
            let out: Vec<_> = rows
                .iter()
                .map(|t| json!({ "repo_id": t.repo_id, "owner": t.owner, "name": t.name }))
                .collect();
            (StatusCode::OK, Json(out)).into_response()
        }
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn accept(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(repo_id): Path<i64>,
) -> Response {
    // accept_transfer is the only gate: it consumes the offer only if it is
    // addressed to this user, so an offer meant for someone else is NotFound.
    // Never 403 - that would confirm the offer exists.
    match state.db.accept_transfer(repo_id, user.id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(DbError::NotFound) => err(StatusCode::NOT_FOUND, "no_such_transfer"),
        Err(DbError::Conflict) => err(StatusCode::CONFLICT, "name_taken"),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn decline(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(repo_id): Path<i64>,
) -> Response {
    // Only the recipient may decline, and declining an offer that is not yours
    // must not tell you it exists. cancel_transfer_for is the only gate: it
    // deletes only the offer addressed to this user, so a re-pointed offer
    // cannot be deleted out from under the new recipient.
    match state.db.cancel_transfer_for(repo_id, user.id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(DbError::NotFound) => err(StatusCode::NOT_FOUND, "no_such_transfer"),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

#[cfg(test)]
mod tests {
    use crate::git_http::PushConfig;
    use crate::handlers::{router, test_app_state, AppState};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::response::Response;
    use gitfee_db::Access;
    use gitfee_git::Store;
    use http_body_util::BodyExt;
    use tempfile::TempDir;
    use tower::ServiceExt;

    async fn send(state: &AppState, method: &str, uri: &str, token: Option<&str>, body: &str) -> Response {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(t) = token {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        req = req.header("content-type", "application/json");
        router(state.clone())
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap()
    }

    async fn json(res: Response) -> serde_json::Value {
        let b = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&b).unwrap_or(serde_json::Value::Null)
    }

    #[tokio::test]
    async fn an_admin_collaborator_cannot_propose_a_transfer() {
        // The reason Access::Owner exists.
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        state.db.upsert_collaborator(&repo, bob.id, Access::Admin).await.unwrap();

        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let res = send(&state, "POST", "/api/repos/alice/site/transfer", Some(&bob_tok), r#"{"to":"bob"}"#).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(state.db.find_transfer(repo.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn the_owner_proposes_and_the_recipient_accepts() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();

        let alice_tok = state.sessions.create(alice.id, 3600).await.unwrap();
        let res = send(&state, "POST", "/api/repos/alice/site/transfer", Some(&alice_tok), r#"{"to":"bob"}"#).await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let inbox = json(send(&state, "GET", "/api/transfers", Some(&bob_tok), "").await).await;
        assert_eq!(inbox[0]["owner"], "alice");
        assert_eq!(inbox[0]["name"], "site");

        let uri = format!("/api/transfers/{}/accept", repo.id);
        let res = send(&state, "POST", &uri, Some(&bob_tok), "").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        let (r, access) = state.db.find_repo_visible_to("bob", "site", Some(bob.id)).await.unwrap().unwrap();
        assert_eq!(r.owner_id, bob.id);
        assert_eq!(access, Access::Owner);
    }

    #[tokio::test]
    async fn a_stranger_cannot_accept_someone_elses_offer() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = state.db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        state.db.propose_transfer(&repo, bob.id).await.unwrap();

        let carol_tok = state.sessions.create(carol.id, 3600).await.unwrap();
        let uri = format!("/api/transfers/{}/accept", repo.id);
        let res = send(&state, "POST", &uri, Some(&carol_tok), "").await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        let (r, _) = state.db.find_repo_visible_to("alice", "site", Some(alice.id)).await.unwrap().unwrap();
        assert_eq!(r.owner_id, alice.id);
    }

    #[tokio::test]
    async fn a_stranger_cannot_decline_someone_elses_offer() {
        // 404, never 403: declining an offer that is not yours must not tell
        // you it exists. And it must leave the offer standing.
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = state.db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        state.db.propose_transfer(&repo, bob.id).await.unwrap();

        let carol_tok = state.sessions.create(carol.id, 3600).await.unwrap();
        let uri = format!("/api/transfers/{}", repo.id);
        let res = send(&state, "DELETE", &uri, Some(&carol_tok), "").await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // Carol's decline must not have withdrawn the offer meant for bob.
        assert_eq!(state.db.find_transfer(repo.id).await.unwrap(), Some(bob.id));
    }

    #[tokio::test]
    async fn proposing_a_transfer_on_a_private_repo_you_cannot_read_is_404() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        state.db.create_repo(alice.id, "vault", "private").await.unwrap();

        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let denied = send(&state, "POST", "/api/repos/alice/vault/transfer", Some(&bob_tok), r#"{"to":"bob"}"#).await;
        let absent = send(&state, "POST", "/api/repos/alice/ghost/transfer", Some(&bob_tok), r#"{"to":"bob"}"#).await;
        assert_eq!(denied.status(), StatusCode::NOT_FOUND);
        assert_eq!(absent.status(), StatusCode::NOT_FOUND);
        // Denial and absence must be the SAME response, not just the same
        // status - a body divergence would still be a covert oracle.
        assert_eq!(json(denied).await, json(absent).await);
    }

    #[tokio::test]
    async fn transferring_to_yourself_or_an_unknown_user_is_rejected() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        state.db.create_repo(alice.id, "site", "public").await.unwrap();
        let tok = state.sessions.create(alice.id, 3600).await.unwrap();

        let me = send(&state, "POST", "/api/repos/alice/site/transfer", Some(&tok), r#"{"to":"alice"}"#).await;
        assert_eq!(me.status(), StatusCode::BAD_REQUEST);

        let ghost = send(&state, "POST", "/api/repos/alice/site/transfer", Some(&tok), r#"{"to":"nobody"}"#).await;
        assert_eq!(ghost.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_owner_can_cancel_and_the_recipient_can_decline() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        let alice_tok = state.sessions.create(alice.id, 3600).await.unwrap();
        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();

        state.db.propose_transfer(&repo, bob.id).await.unwrap();
        let res = send(&state, "DELETE", "/api/repos/alice/site/transfer", Some(&alice_tok), "").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        assert_eq!(state.db.find_transfer(repo.id).await.unwrap(), None);

        state.db.propose_transfer(&repo, bob.id).await.unwrap();
        let uri = format!("/api/transfers/{}", repo.id);
        let res = send(&state, "DELETE", &uri, Some(&bob_tok), "").await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        assert_eq!(state.db.find_transfer(repo.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn the_owner_sees_who_the_repo_was_offered_to() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        let alice_tok = state.sessions.create(alice.id, 3600).await.unwrap();

        let before = send(&state, "GET", "/api/repos/alice/site/transfer", Some(&alice_tok), "").await;
        assert_eq!(before.status(), StatusCode::OK);
        assert_eq!(json(before).await, serde_json::Value::Null);

        state.db.propose_transfer(&repo, bob.id).await.unwrap();
        let after = json(send(&state, "GET", "/api/repos/alice/site/transfer", Some(&alice_tok), "").await).await;
        assert_eq!(after["to"], "bob");
    }

    #[tokio::test]
    async fn an_admin_collaborator_cannot_see_the_pending_offer() {
        // Same gate as propose: who the repo is being handed to is the owner's business.
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = state.db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        state.db.upsert_collaborator(&repo, bob.id, Access::Admin).await.unwrap();
        state.db.propose_transfer(&repo, carol.id).await.unwrap();

        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let res = send(&state, "GET", "/api/repos/alice/site/transfer", Some(&bob_tok), "").await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_pat_cannot_give_away_a_repo() {
        // AuthUser is session-only: it resolves the bearer token via
        // state.sessions.user_id() and never calls verify_token. Pin it here so
        // a future PAT branch on AuthUser cannot silently hand away a repo.
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        state.db.create_repo(alice.id, "site", "public").await.unwrap();
        let pat = state.db.create_token(alice.id, "laptop").await.unwrap().0;

        let res = send(&state, "POST", "/api/repos/alice/site/transfer", Some(&pat), r#"{"to":"bob"}"#).await;
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn accepting_a_transfer_into_a_name_you_already_have_is_409() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        // Bob already owns a repo named "site" of his own.
        state.db.create_repo(bob.id, "site", "public").await.unwrap();

        let alice_tok = state.sessions.create(alice.id, 3600).await.unwrap();
        let res = send(&state, "POST", "/api/repos/alice/site/transfer", Some(&alice_tok), r#"{"to":"bob"}"#).await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let uri = format!("/api/transfers/{}/accept", repo.id);
        let res = send(&state, "POST", &uri, Some(&bob_tok), "").await;
        assert_eq!(res.status(), StatusCode::CONFLICT);
        assert_eq!(json(res).await["error"], "name_taken");
    }
}
