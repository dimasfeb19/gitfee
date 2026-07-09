use crate::handlers::AppState;
use axum::Json;
use axum::Router;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use gitfee_db::{DbError, User};
use serde::Deserialize;
use serde_json::json;

/// The authenticated user, resolved from an `Authorization: Bearer <token>`
/// session token.
pub struct AuthUser(pub User);

/// Pull a bearer token out of the Authorization header.
pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let t = raw.strip_prefix("Bearer ").or_else(|| raw.strip_prefix("bearer "))?;
    Some(t.trim().to_string())
}

/// Map a DbError to an HTTP response for the auth and repo routes.
pub fn db_error_response(e: &DbError) -> Response {
    let (code, slug) = match e {
        DbError::Conflict => (StatusCode::CONFLICT, "conflict"),
        DbError::InvalidName => (StatusCode::BAD_REQUEST, "invalid_name"),
        DbError::BadCredentials => (StatusCode::UNAUTHORIZED, "bad_credentials"),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    (code, Json(json!({ "error": slug }))).into_response()
}

fn unauthorized() -> Response {
    (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response()
}

fn internal() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "internal" }))).into_response()
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = bearer(&parts.headers).ok_or_else(unauthorized)?;
        let uid = state
            .sessions
            .user_id(&token)
            .await
            .map_err(|_| internal())?
            .ok_or_else(unauthorized)?;
        let user = state
            .db
            .find_user(uid)
            .await
            .map_err(|_| internal())?
            .ok_or_else(unauthorized)?;
        Ok(AuthUser(user))
    }
}

fn user_json(u: &User) -> serde_json::Value {
    json!({ "id": u.id, "username": u.username, "email": u.email })
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
}

#[derive(Deserialize)]
struct RegisterReq {
    username: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginReq {
    username: String,
    password: String,
}

async fn register(State(state): State<AppState>, Json(req): Json<RegisterReq>) -> Response {
    let user = match state.db.create_user(&req.username, &req.email, &req.password).await {
        Ok(u) => u,
        Err(e) => return db_error_response(&e),
    };
    let token = match state.sessions.create(user.id, state.session_ttl).await {
        Ok(t) => t,
        Err(_) => return internal(),
    };
    (StatusCode::CREATED, Json(json!({ "token": token, "user": user_json(&user) }))).into_response()
}

async fn login(State(state): State<AppState>, Json(req): Json<LoginReq>) -> Response {
    let user = match state.db.verify_login(&req.username, &req.password).await {
        Ok(u) => u,
        Err(e) => return db_error_response(&e),
    };
    let token = match state.sessions.create(user.id, state.session_ttl).await {
        Ok(t) => t,
        Err(_) => return internal(),
    };
    (StatusCode::OK, Json(json!({ "token": token, "user": user_json(&user) }))).into_response()
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = bearer(&headers) else {
        return unauthorized();
    };
    let _ = state.sessions.revoke(&token).await;
    StatusCode::NO_CONTENT.into_response()
}

async fn me(user: AuthUser) -> Response {
    (StatusCode::OK, Json(json!({ "user": user_json(&user.0) }))).into_response()
}

#[cfg(test)]
mod tests {
    use crate::handlers::{router, test_app_state};
    use crate::git_http::PushConfig;
    use gitfee_git::Store;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn call(app: axum::Router, method: &str, uri: &str, bearer: Option<&str>, body: serde_json::Value) -> (StatusCode, serde_json::Value) {
        let mut req = Request::builder().method(method).uri(uri).header("content-type", "application/json");
        if let Some(t) = bearer {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        let res = app.oneshot(req.body(Body::from(serde_json::to_vec(&body).unwrap())).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = if bytes.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&bytes).unwrap() };
        (status, json)
    }

    #[tokio::test]
    async fn register_login_me_logout_flow() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let app = || router(state.clone());

        let (s, j) = call(app(), "POST", "/auth/register", None, serde_json::json!({"username":"alice","email":"a@e.co","password":"s3cret"})).await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(j["user"]["username"], "alice");
        assert!(j["token"].as_str().is_some_and(|t| !t.is_empty()));

        // duplicate username -> 409
        let (s, _) = call(app(), "POST", "/auth/register", None, serde_json::json!({"username":"alice","email":"a2@e.co","password":"x"})).await;
        assert_eq!(s, StatusCode::CONFLICT);

        let (s, j) = call(app(), "POST", "/auth/login", None, serde_json::json!({"username":"alice","password":"s3cret"})).await;
        assert_eq!(s, StatusCode::OK);
        let token = j["token"].as_str().unwrap().to_string();

        // bad password -> 401
        let (s, _) = call(app(), "POST", "/auth/login", None, serde_json::json!({"username":"alice","password":"nope"})).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // me with token -> 200; without -> 401
        let (s, j) = call(app(), "GET", "/auth/me", Some(&token), serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["user"]["username"], "alice");
        let (s, _) = call(app(), "GET", "/auth/me", None, serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // logout revokes the session
        let (s, _) = call(app(), "POST", "/auth/logout", Some(&token), serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (s, _) = call(app(), "GET", "/auth/me", Some(&token), serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
    }
}
