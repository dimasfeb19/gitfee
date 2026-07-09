use crate::handlers::AppState;
use axum::Json;
use axum::Router;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use gitfee_db::{DbError, KeyInfo, TokenInfo, User};
use serde::Deserialize;
use serde_json::json;

/// The authenticated user, resolved from an `Authorization: Bearer <token>`
/// session token.
pub struct AuthUser(pub User);

/// Pull a bearer token out of the Authorization header.
pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let t = raw
        .strip_prefix("Bearer ")
        .or_else(|| raw.strip_prefix("bearer "))?;
    Some(t.trim().to_string())
}

/// Map a DbError to an HTTP response for the auth and repo routes.
pub fn db_error_response(e: &DbError) -> Response {
    let (code, slug) = match e {
        DbError::Conflict => (StatusCode::CONFLICT, "conflict"),
        DbError::InvalidName => (StatusCode::BAD_REQUEST, "invalid_name"),
        DbError::InvalidKey => (StatusCode::BAD_REQUEST, "invalid_key"),
        DbError::BadCredentials => (StatusCode::UNAUTHORIZED, "bad_credentials"),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    (code, Json(json!({ "error": slug }))).into_response()
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "unauthorized" })),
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

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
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

/// The viewer, if the request carries usable credentials. Absent, malformed,
/// and unverifiable tokens all resolve to `None` rather than rejecting, so
/// anonymous reads of public repos still succeed.
// wired into a route by task 4
#[allow(dead_code)]
pub struct OptionalUser(pub Option<User>);

#[allow(dead_code)]
const PAT_PREFIX: &str = "gitfee_pat_";

impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(token) = bearer(&parts.headers) else {
            return Ok(OptionalUser(None));
        };
        let uid = if token.starts_with(PAT_PREFIX) {
            state.db.verify_token(&token).await
        } else {
            state.sessions.user_id(&token).await
        };
        let Some(uid) = uid.map_err(|_| internal())? else {
            return Ok(OptionalUser(None));
        };
        Ok(OptionalUser(
            state.db.find_user(uid).await.map_err(|_| internal())?,
        ))
    }
}

fn user_json(u: &User) -> serde_json::Value {
    json!({ "id": u.id, "username": u.username, "email": u.email })
}

fn token_info_json(t: &TokenInfo) -> serde_json::Value {
    json!({ "id": t.id, "name": t.name, "created_at": t.created_at })
}

fn key_info_json(k: &KeyInfo) -> serde_json::Value {
    json!({ "id": k.id, "name": k.name, "algo": k.algo, "fingerprint": k.fingerprint, "created_at": k.created_at })
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/tokens", post(create_token).get(list_tokens))
        .route("/auth/tokens/{id}", axum::routing::delete(delete_token))
        .route("/auth/keys", post(create_key).get(list_keys))
        .route("/auth/keys/{id}", axum::routing::delete(delete_key))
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

#[derive(Deserialize)]
struct CreateTokenReq {
    name: String,
}

#[derive(Deserialize)]
struct CreateKeyReq {
    name: String,
    key: String,
}

async fn register(State(state): State<AppState>, Json(req): Json<RegisterReq>) -> Response {
    let user = match state
        .db
        .create_user(&req.username, &req.email, &req.password)
        .await
    {
        Ok(u) => u,
        Err(e) => return db_error_response(&e),
    };
    let token = match state.sessions.create(user.id, state.session_ttl).await {
        Ok(t) => t,
        Err(_) => return internal(),
    };
    (
        StatusCode::CREATED,
        Json(json!({ "token": token, "user": user_json(&user) })),
    )
        .into_response()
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
    (
        StatusCode::OK,
        Json(json!({ "token": token, "user": user_json(&user) })),
    )
        .into_response()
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

async fn create_token(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateTokenReq>,
) -> Response {
    match state.db.create_token(user.0.id, &req.name).await {
        Ok((raw, info)) => {
            let mut body = token_info_json(&info);
            body["token"] = json!(raw);
            (StatusCode::CREATED, Json(body)).into_response()
        }
        Err(e) => db_error_response(&e),
    }
}

async fn list_tokens(State(state): State<AppState>, user: AuthUser) -> Response {
    match state.db.list_tokens(user.0.id).await {
        Ok(list) => {
            let arr: Vec<serde_json::Value> = list.iter().map(token_info_json).collect();
            (StatusCode::OK, Json(arr)).into_response()
        }
        Err(e) => db_error_response(&e),
    }
}

async fn delete_token(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Response {
    match state.db.delete_token(user.0.id, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => db_error_response(&e),
    }
}

async fn create_key(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateKeyReq>,
) -> Response {
    match state.db.add_key(user.0.id, &req.name, &req.key).await {
        Ok(info) => (StatusCode::CREATED, Json(key_info_json(&info))).into_response(),
        Err(e) => db_error_response(&e),
    }
}

async fn list_keys(State(state): State<AppState>, user: AuthUser) -> Response {
    match state.db.list_keys(user.0.id).await {
        Ok(list) => {
            let arr: Vec<serde_json::Value> = list.iter().map(key_info_json).collect();
            (StatusCode::OK, Json(arr)).into_response()
        }
        Err(e) => db_error_response(&e),
    }
}

async fn delete_key(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Response {
    match state.db.delete_key(user.0.id, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => db_error_response(&e),
    }
}

#[cfg(test)]
mod tests {
    use crate::git_http::PushConfig;
    use crate::handlers::{router, test_app_state};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use gitfee_git::Store;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn call(
        app: axum::Router,
        method: &str,
        uri: &str,
        bearer: Option<&str>,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(t) = bearer {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        let res = app
            .oneshot(
                req.body(Body::from(serde_json::to_vec(&body).unwrap()))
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
    async fn optional_user_resolves_session_pat_and_anonymous() {
        use axum::routing::get;

        async fn whoami(user: crate::auth::OptionalUser) -> String {
            match user.0 {
                Some(u) => u.username,
                None => "anonymous".to_string(),
            }
        }

        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let session = state.sessions.create(alice.id, 3600).await.unwrap();
        let (pat, _) = state.db.create_token(alice.id, "dev").await.unwrap();

        let app = || {
            axum::Router::new()
                .route("/whoami", get(whoami))
                .with_state(state.clone())
        };

        let body = |bearer: Option<&str>| {
            let mut req = Request::builder().method("GET").uri("/whoami");
            if let Some(t) = bearer {
                req = req.header("authorization", format!("Bearer {t}"));
            }
            let app = app();
            async move {
                let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
                assert_eq!(res.status(), StatusCode::OK);
                let bytes = res.into_body().collect().await.unwrap().to_bytes();
                String::from_utf8(bytes.to_vec()).unwrap()
            }
        };

        assert_eq!(body(Some(&session)).await, "alice");
        assert_eq!(body(Some(&pat)).await, "alice");
        assert_eq!(body(None).await, "anonymous");
        assert_eq!(body(Some("gitfee_pat_garbage")).await, "anonymous");
        assert_eq!(body(Some("not-a-real-session")).await, "anonymous");
    }

    #[tokio::test]
    async fn register_login_me_logout_flow() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let app = || router(state.clone());

        let (s, j) = call(
            app(),
            "POST",
            "/auth/register",
            None,
            serde_json::json!({"username":"alice","email":"a@e.co","password":"s3cret"}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(j["user"]["username"], "alice");
        assert!(j["token"].as_str().is_some_and(|t| !t.is_empty()));

        // duplicate username -> 409
        let (s, _) = call(
            app(),
            "POST",
            "/auth/register",
            None,
            serde_json::json!({"username":"alice","email":"a2@e.co","password":"x"}),
        )
        .await;
        assert_eq!(s, StatusCode::CONFLICT);

        let (s, j) = call(
            app(),
            "POST",
            "/auth/login",
            None,
            serde_json::json!({"username":"alice","password":"s3cret"}),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let token = j["token"].as_str().unwrap().to_string();

        // bad password -> 401
        let (s, _) = call(
            app(),
            "POST",
            "/auth/login",
            None,
            serde_json::json!({"username":"alice","password":"nope"}),
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // me with token -> 200; without -> 401
        let (s, j) = call(
            app(),
            "GET",
            "/auth/me",
            Some(&token),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["user"]["username"], "alice");
        let (s, _) = call(app(), "GET", "/auth/me", None, serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // logout revokes the session
        let (s, _) = call(
            app(),
            "POST",
            "/auth/logout",
            Some(&token),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (s, _) = call(
            app(),
            "GET",
            "/auth/me",
            Some(&token),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn token_crud_flow() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let app = || router(state.clone());

        // register to get a session
        let (_s, j) = call(
            app(),
            "POST",
            "/auth/register",
            None,
            serde_json::json!({"username":"alice","email":"a@e.co","password":"s3cret"}),
        )
        .await;
        let session = j["token"].as_str().unwrap().to_string();

        // no session -> 401 on every token route
        let (s, _) = call(app(), "GET", "/auth/tokens", None, serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // create -> 201 with the raw token present exactly here
        let (s, j) = call(
            app(),
            "POST",
            "/auth/tokens",
            Some(&session),
            serde_json::json!({"name":"laptop"}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert!(
            j["token"]
                .as_str()
                .is_some_and(|t| t.starts_with("gitfee_pat_"))
        );
        assert_eq!(j["name"], "laptop");
        let id = j["id"].as_i64().unwrap();

        // list -> 200, shows the token, no raw/hash field
        let (s, j) = call(
            app(),
            "GET",
            "/auth/tokens",
            Some(&session),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j.as_array().unwrap().len(), 1);
        assert_eq!(j[0]["name"], "laptop");
        assert!(j[0]["token"].is_null());

        // blank name -> 400
        let (s, _) = call(
            app(),
            "POST",
            "/auth/tokens",
            Some(&session),
            serde_json::json!({"name":"  "}),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);

        // delete -> 204, then list is empty
        let (s, _) = call(
            app(),
            "DELETE",
            &format!("/auth/tokens/{id}"),
            Some(&session),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (_s, j) = call(
            app(),
            "GET",
            "/auth/tokens",
            Some(&session),
            serde_json::Value::Null,
        )
        .await;
        assert!(j.as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn key_crud_flow() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let app = || router(state.clone());
        let (_s, j) = call(
            app(),
            "POST",
            "/auth/register",
            None,
            serde_json::json!({"username":"alice","email":"a@e.co","password":"s3cret"}),
        )
        .await;
        let session = j["token"].as_str().unwrap().to_string();

        // no session -> 401
        let (s, _) = call(app(), "GET", "/auth/keys", None, serde_json::Value::Null).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // valid key -> 201 with fingerprint
        let key =
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHe0Y62Q2my8QZcsHMXXjfOC2s7xoY3fXxIVclCHIHK8 test";
        let (s, j) = call(
            app(),
            "POST",
            "/auth/keys",
            Some(&session),
            serde_json::json!({"name":"laptop","key":key}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert!(j["fingerprint"].as_str().unwrap().starts_with("SHA256:"));
        let id = j["id"].as_i64().unwrap();

        // list -> 200 length 1
        let (s, j) = call(
            app(),
            "GET",
            "/auth/keys",
            Some(&session),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j.as_array().unwrap().len(), 1);

        // malformed -> 400
        let (s, _) = call(
            app(),
            "POST",
            "/auth/keys",
            Some(&session),
            serde_json::json!({"name":"x","key":"nope"}),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);

        // delete -> 204 then empty
        let (s, _) = call(
            app(),
            "DELETE",
            &format!("/auth/keys/{id}"),
            Some(&session),
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (_s, j) = call(
            app(),
            "GET",
            "/auth/keys",
            Some(&session),
            serde_json::Value::Null,
        )
        .await;
        assert!(j.as_array().unwrap().is_empty());
    }
}
