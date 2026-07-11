use crate::handlers::AppState;
use axum::Router;
use axum::body::Body;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use gitfee_db::Access;
use gitfee_git::GitError;
use serde::Deserialize;
use std::process::Stdio;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio_util::io::ReaderStream;

/// Push config, read once at startup.
#[derive(Clone)]
pub struct PushConfig {
    pub create: bool,
}

impl PushConfig {
    /// Config used by tests; push-create off.
    #[cfg(test)]
    pub fn disabled() -> Self {
        PushConfig { create: false }
    }
}

/// Parse a truthy env value: `1/true/yes/on` (case-insensitive) count as true, else false.
pub fn parse_bool(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/{owner}/{repo}/info/refs", get(get_info_refs))
        .route("/{owner}/{repo}/git-upload-pack", post(post_upload_pack))
        .route("/{owner}/{repo}/git-receive-pack", post(post_receive_pack))
}

fn pkt_line(payload: &str) -> String {
    format!("{:04x}{}", payload.len() + 4, payload)
}

fn strip_git_suffix(repo: &str) -> &str {
    repo.strip_suffix(".git").unwrap_or(repo)
}

/// Max size of a decompressed upload-pack request body. Generous for real
/// negotiation while bounding gzip-bomb expansion.
const MAX_DECOMPRESSED: u64 = 50 * 1024 * 1024;

#[derive(Deserialize)]
pub struct InfoRefsQuery {
    service: Option<String>,
}

fn git_protocol_env(cmd: &mut Command, headers: &HeaderMap) {
    if let Some(proto) = headers.get("git-protocol").and_then(|v| v.to_str().ok()) {
        cmd.env("GIT_PROTOCOL", proto);
    }
}

fn parse_basic(headers: &HeaderMap) -> Option<(String, String)> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let b64 = raw
        .strip_prefix("Basic ")
        .or_else(|| raw.strip_prefix("basic "))?;
    let decoded = STANDARD.decode(b64.trim()).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (user, pass) = text.split_once(':')?;
    Some((user.to_string(), pass.to_string()))
}

fn unauthorized() -> Response {
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header(header::WWW_AUTHENTICATE, "Basic realm=\"gitfee\"")
        .body(Body::empty())
        .unwrap()
}

fn map_path_err(e: GitError) -> Response {
    match e {
        GitError::RepoNotFound | GitError::InvalidName => StatusCode::NOT_FOUND.into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The viewer behind a Basic credential. `Ok(None)` covers absent, malformed,
/// and unverifiable credentials alike — all of them get a challenge, never a 404.
#[allow(clippy::result_large_err)]
async fn basic_viewer(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<gitfee_db::User>, Response> {
    let Some((_user_field, token)) = parse_basic(headers) else {
        return Ok(None);
    };
    let uid = match state.db.verify_token(&token).await {
        Ok(Some(uid)) => uid,
        Ok(None) => return Ok(None),
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    };
    state
        .db
        .find_user(uid)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Authorize a fetch. Without a verified viewer the answer is a challenge, so
/// git prompts; with one, an unreadable repo is indistinguishable from a
/// missing one.
#[allow(clippy::result_large_err)]
async fn authorize_read(
    state: &AppState,
    owner: &str,
    name: &str,
    headers: &HeaderMap,
) -> Result<std::path::PathBuf, Response> {
    let viewer = basic_viewer(state, headers).await?;
    let found = state
        .db
        .find_repo_visible_to(owner, name, viewer.as_ref().map(|u| u.id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())?;
    match found {
        Some((r, access)) if access >= Access::Read => {
            state.store.repo_path(r.id).map_err(map_path_err)
        }
        _ if viewer.is_none() => Err(unauthorized()),
        _ => Err(StatusCode::NOT_FOUND.into_response()),
    }
}

/// Authenticate a push by its Basic-auth token and authorize it against repo
/// access, returning the on-disk repo path. The username field is ignored;
/// the token identifies the user. Push-create makes a repo owned by the token
/// user when the URL owner matches their username.
#[allow(clippy::result_large_err)]
async fn authorize_push(
    state: &AppState,
    owner: &str,
    name: &str,
    headers: &HeaderMap,
) -> Result<std::path::PathBuf, Response> {
    let Some(user) = basic_viewer(state, headers).await? else {
        return Err(unauthorized());
    };
    match state.db.find_repo_visible_to(owner, name, Some(user.id)).await {
        Ok(Some((repo, access))) => {
            if access < Access::Read {
                return Err(StatusCode::NOT_FOUND.into_response());
            }
            if access < Access::Write {
                return Err(StatusCode::FORBIDDEN.into_response());
            }
            state.store.repo_path(repo.id).map_err(map_path_err)
        }
        Ok(None) => {
            if !state.push.create {
                return Err(StatusCode::NOT_FOUND.into_response());
            }
            if !owner.eq_ignore_ascii_case(&user.username) {
                return Err(StatusCode::NOT_FOUND.into_response());
            }
            let repo = match state.db.create_repo(user.id, name, "public").await {
                Ok(r) => r,
                Err(gitfee_db::DbError::InvalidName) => {
                    return Err(StatusCode::NOT_FOUND.into_response());
                }
                Err(gitfee_db::DbError::Conflict) => {
                    // created concurrently between the find and the insert; re-resolve
                    match state.db.find_repo_visible_to(owner, name, Some(user.id)).await {
                        Ok(Some((r, access))) if access >= Access::Write => {
                            return state.store.repo_path(r.id).map_err(map_path_err);
                        }
                        _ => return Err(StatusCode::FORBIDDEN.into_response()),
                    }
                }
                Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
            };
            match state.store.ensure_repo_path(repo.id) {
                Ok(p) => Ok(p),
                Err(_) => {
                    let _ = state.db.delete_repo(repo.id).await;
                    Err(StatusCode::INTERNAL_SERVER_ERROR.into_response())
                }
            }
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    }
}

/// Run `git <service-without-git-> --stateless-rpc --advertise-refs <path>` and
/// wrap it in the smart-HTTP advertisement preamble. Shared by upload/receive-pack.
async fn advertise(path: &std::path::Path, service: &str, headers: &HeaderMap) -> Response {
    let sub = service.strip_prefix("git-").unwrap_or(service);
    let mut cmd = Command::new("git");
    cmd.arg(sub)
        .arg("--stateless-rpc")
        .arg("--advertise-refs")
        .arg(path);
    git_protocol_env(&mut cmd, headers);

    let output = match cmd.output().await {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            eprintln!(
                "gitfee: info/refs {sub} failed ({}): {}",
                o.status,
                String::from_utf8_lossy(&o.stderr)
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        Err(e) => {
            eprintln!("gitfee: failed to spawn git {sub}: {e}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let mut body = Vec::new();
    body.extend_from_slice(pkt_line(&format!("# service={service}\n")).as_bytes());
    body.extend_from_slice(b"0000");
    body.extend_from_slice(&output.stdout);

    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            format!("application/x-{service}-advertisement"),
        )
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(body))
        .unwrap()
}

/// Decode the request body, gunzipping if `Content-Encoding: gzip`, bounded by
/// `MAX_DECOMPRESSED`. Returns the status to reply with on failure.
fn decode_body(headers: &HeaderMap, body: &[u8]) -> Result<Vec<u8>, StatusCode> {
    let is_gzip = headers
        .get(header::CONTENT_ENCODING)
        .and_then(|v| v.to_str().ok())
        == Some("gzip");
    if !is_gzip {
        return Ok(body.to_vec());
    }
    use std::io::Read;
    let mut decoder = flate2::read::GzDecoder::new(body).take(MAX_DECOMPRESSED + 1);
    let mut buf = Vec::new();
    if decoder.read_to_end(&mut buf).is_err() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if buf.len() as u64 > MAX_DECOMPRESSED {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    Ok(buf)
}

/// Run `git <service-without-git-> --stateless-rpc <path>`: feed `input` to
/// stdin, stream stdout as the response body. Shared by upload/receive-pack.
fn stream_git_rpc(
    path: &std::path::Path,
    service: &str,
    input: Vec<u8>,
    headers: &HeaderMap,
) -> Response {
    let sub = service.strip_prefix("git-").unwrap_or(service);
    let mut cmd = Command::new("git");
    cmd.arg(sub)
        .arg("--stateless-rpc")
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    git_protocol_env(&mut cmd, headers);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("gitfee: failed to spawn git {sub}: {e}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let stdout = child.stdout.take().expect("stdout piped");
    // Own the child in a task: feed stdin, close it, then reap the process.
    tokio::spawn(async move {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&input).await;
            let _ = stdin.shutdown().await;
        }
        let _ = child.wait().await;
    });

    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            format!("application/x-{service}-result"),
        )
        .body(Body::from_stream(ReaderStream::new(stdout)))
        .unwrap()
}

async fn get_info_refs(
    State(state): State<AppState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<InfoRefsQuery>,
    headers: HeaderMap,
) -> Response {
    let name = strip_git_suffix(&repo);
    match q.service.as_deref() {
        Some("git-upload-pack") => {
            let path = match authorize_read(&state, &owner, name, &headers).await {
                Ok(p) => p,
                Err(resp) => return resp,
            };
            advertise(&path, "git-upload-pack", &headers).await
        }
        Some("git-receive-pack") => {
            let path = match authorize_push(&state, &owner, name, &headers).await {
                Ok(p) => p,
                Err(resp) => return resp,
            };
            advertise(&path, "git-receive-pack", &headers).await
        }
        _ => (StatusCode::FORBIDDEN, "unsupported service").into_response(),
    }
}

async fn post_upload_pack(
    State(state): State<AppState>,
    Path((owner, repo)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if content_type != "application/x-git-upload-pack-request" {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }

    let name = strip_git_suffix(&repo);
    let path = match authorize_read(&state, &owner, name, &headers).await {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let input = match decode_body(&headers, &body) {
        Ok(i) => i,
        Err(status) => return status.into_response(),
    };
    stream_git_rpc(&path, "git-upload-pack", input, &headers)
}

async fn post_receive_pack(
    State(state): State<AppState>,
    Path((owner, repo)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if content_type != "application/x-git-receive-pack-request" {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }

    let name = strip_git_suffix(&repo);
    let path = match authorize_push(&state, &owner, name, &headers).await {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let input = match decode_body(&headers, &body) {
        Ok(i) => i,
        Err(status) => return status.into_response(),
    };
    stream_git_rpc(&path, "git-receive-pack", input, &headers)
}

#[cfg(test)]
mod tests {
    use super::PushConfig;
    use crate::handlers::test_app_state;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use gitfee_git::Store;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[test]
    fn parse_bool_truthy_and_falsey() {
        for t in ["1", "true", "TRUE", "yes", "on", " true "] {
            assert!(super::parse_bool(t), "{t:?} should be true");
        }
        for f in ["0", "false", "no", "off", "", "maybe"] {
            assert!(!super::parse_bool(f), "{f:?} should be false");
        }
    }

    /// Seed repo `repo_id` with one commit on `main` containing README.md ("# hi\n").
    fn seed(root: &std::path::Path, repo_id: i64) {
        let path = Store::new(root).ensure_repo_path(repo_id).unwrap();
        let repo = git2::Repository::open_bare(&path).unwrap();
        repo.set_head("refs/heads/main").unwrap();
        let sig = git2::Signature::new("T", "t@e.com", &git2::Time::new(1_700_000_000, 0)).unwrap();
        let readme = repo.blob(b"# hi\n").unwrap();
        let mut tb = repo.treebuilder(None).unwrap();
        tb.insert("README.md", readme, git2::FileMode::Blob.into())
            .unwrap();
        let tree = repo.find_tree(tb.write().unwrap()).unwrap();
        repo.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
            .unwrap();
    }

    async fn app_with_seed(tmp: &tempfile::TempDir) -> axum::Router {
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let demo = state.db.create_user("demo", "demo@e.co", "p").await.unwrap();
        let hello = state
            .db
            .create_repo(demo.id, "hello", "public")
            .await
            .unwrap();
        seed(tmp.path(), hello.id);
        crate::handlers::router(state)
    }

    /// Router where alice owns a private "secret" and a public "open", bob is a
    /// stranger with a PAT. Returns (router, alice_pat, bob_pat).
    async fn read_fixture(tmp: &tempfile::TempDir) -> (axum::Router, String, String) {
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let secret = state
            .db
            .create_repo(alice.id, "secret", "private")
            .await
            .unwrap();
        let open = state
            .db
            .create_repo(alice.id, "open", "public")
            .await
            .unwrap();
        seed(tmp.path(), secret.id);
        seed(tmp.path(), open.id);
        let (alice_pat, _) = state.db.create_token(alice.id, "dev").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let (bob_pat, _) = state.db.create_token(bob.id, "dev").await.unwrap();
        (crate::handlers::router(state), alice_pat, bob_pat)
    }

    async fn info_refs(
        app: axum::Router,
        path: &str,
        auth: Option<String>,
    ) -> axum::http::Response<Body> {
        let mut req = Request::builder().uri(format!("{path}/info/refs?service=git-upload-pack"));
        if let Some(a) = auth {
            req = req.header("authorization", a);
        }
        app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap()
    }

    /// A router where user "demo" owns "demo/hello" (db row + on-disk bare repo)
    /// and holds a PAT. Also seeds a second user "mallory" with a PAT (a
    /// non-owner). Returns (router, demo_token, mallory_token).
    async fn push_fixture(tmp: &tempfile::TempDir, create: bool) -> (axum::Router, String, String) {
        let state = test_app_state(Store::new(tmp.path()), PushConfig { create }).await;
        let demo = state
            .db
            .create_user("demo", "demo@e.co", "p")
            .await
            .unwrap();
        let hello = state
            .db
            .create_repo(demo.id, "hello", "public")
            .await
            .unwrap();
        seed(tmp.path(), hello.id);
        let (demo_tok, _) = state.db.create_token(demo.id, "dev").await.unwrap();
        let mallory = state
            .db
            .create_user("mallory", "m@e.co", "p")
            .await
            .unwrap();
        let (mal_tok, _) = state.db.create_token(mallory.id, "dev").await.unwrap();
        (crate::handlers::router(state), demo_tok, mal_tok)
    }

    fn basic_header(user: &str, pass: &str) -> String {
        use base64::{Engine, engine::general_purpose::STANDARD};
        format!("Basic {}", STANDARD.encode(format!("{user}:{pass}")))
    }

    fn gzip(data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[tokio::test]
    async fn info_refs_advertises_upload_pack() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-upload-pack")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get("content-type").unwrap(),
            "application/x-git-upload-pack-advertisement"
        );
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.starts_with("001e# service=git-upload-pack\n0000"),
            "got: {text:?}"
        );
    }

    #[tokio::test]
    async fn info_refs_rejects_receive_pack() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-receive-pack")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn receive_pack_info_refs_requires_auth() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _demo, _mal) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-receive-pack")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            res.headers().get("www-authenticate").unwrap(),
            "Basic realm=\"gitfee\""
        );
    }

    #[tokio::test]
    async fn receive_pack_info_refs_wrong_creds_is_401() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _demo, _mal) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-receive-pack")
                    .header("authorization", basic_header("demo", "gitfee_pat_garbage"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn receive_pack_info_refs_owner_token_advertises() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, demo_tok, _mal) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-receive-pack")
                    .header("authorization", basic_header("demo", &demo_tok))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get("content-type").unwrap(),
            "application/x-git-receive-pack-advertisement"
        );
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.starts_with("001f# service=git-receive-pack\n0000"),
            "got: {text:?}"
        );
    }

    #[tokio::test]
    async fn receive_pack_auth_ignores_basic_username() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, demo_tok, _mal) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-receive-pack")
                    .header("authorization", basic_header("literally-anyone", &demo_tok))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn receive_pack_info_refs_non_owner_is_403() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _demo, mal_tok) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/hello/info/refs?service=git-receive-pack")
                    .header("authorization", basic_header("mallory", &mal_tok))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn info_refs_missing_repo_challenges_anonymous() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/demo/ghost/info/refs?service=git-upload-pack")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn upload_pack_wrong_content_type_is_415() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/hello/git-upload-pack")
                    .header("content-type", "text/plain")
                    .body(Body::from("0000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    #[tokio::test]
    async fn upload_pack_missing_repo_challenges_anonymous() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/ghost/git-upload-pack")
                    .header("content-type", "application/x-git-upload-pack-request")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn anonymous_read_of_private_or_missing_repo_challenges_identically() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _alice, _bob) = read_fixture(&tmp).await;

        let private = info_refs(app.clone(), "/alice/secret", None).await;
        let missing = info_refs(app.clone(), "/alice/ghost", None).await;

        assert_eq!(private.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            private.headers().get("www-authenticate").unwrap(),
            "Basic realm=\"gitfee\""
        );
        assert_eq!(
            private.headers().get("www-authenticate"),
            missing.headers().get("www-authenticate")
        );
    }

    #[tokio::test]
    async fn authenticated_stranger_cannot_distinguish_private_from_missing() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _alice, bob) = read_fixture(&tmp).await;
        let auth = basic_header("bob", &bob);

        let private = info_refs(app.clone(), "/alice/secret", Some(auth.clone())).await;
        let missing = info_refs(app.clone(), "/alice/ghost", Some(auth)).await;

        assert_eq!(private.status(), StatusCode::NOT_FOUND);
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    async fn receive_info_refs(
        app: axum::Router,
        path: &str,
        auth: &str,
    ) -> axum::http::Response<Body> {
        app.oneshot(
            Request::builder()
                .uri(format!("{path}/info/refs?service=git-receive-pack"))
                .header("authorization", auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn push_to_private_is_indistinguishable_from_missing_with_create_on() {
        let tmp = tempfile::TempDir::new().unwrap();
        // alice owns a private "secret"; bob is a stranger with a PAT; push-create ON.
        let state = test_app_state(Store::new(tmp.path()), PushConfig { create: true }).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let secret = state
            .db
            .create_repo(alice.id, "secret", "private")
            .await
            .unwrap();
        seed(tmp.path(), secret.id);
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let (bob_tok, _) = state.db.create_token(bob.id, "dev").await.unwrap();
        let app = crate::handlers::router(state);
        let auth = basic_header("bob", &bob_tok);

        // rule 3 (private bob can't read) vs rule 4 (missing, other namespace, create on)
        let private = receive_info_refs(app.clone(), "/alice/secret", &auth).await;
        let missing = receive_info_refs(app, "/alice/ghost", &auth).await;

        let private_status = private.status();
        let missing_status = missing.status();
        let private_body = private.into_body().collect().await.unwrap().to_bytes();
        let missing_body = missing.into_body().collect().await.unwrap().to_bytes();

        assert_eq!(private_status, StatusCode::NOT_FOUND);
        assert_eq!(private_status, missing_status);
        assert_eq!(private_body, missing_body);
    }

    #[tokio::test]
    async fn bad_credentials_challenge_rather_than_404() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _alice, _bob) = read_fixture(&tmp).await;
        let res = info_refs(
            app,
            "/alice/secret",
            Some(basic_header("alice", "gitfee_pat_garbage")),
        )
        .await;
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn owner_reads_private_and_anyone_reads_public() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, alice, _bob) = read_fixture(&tmp).await;

        let owned = info_refs(
            app.clone(),
            "/alice/secret",
            Some(basic_header("alice", &alice)),
        )
        .await;
        assert_eq!(owned.status(), StatusCode::OK);

        let public = info_refs(app.clone(), "/alice/open", None).await;
        assert_eq!(public.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn upload_pack_post_is_gated_too() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _alice, _bob) = read_fixture(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/alice/secret/git-upload-pack")
                    .header("content-type", "application/x-git-upload-pack-request")
                    .body(Body::from("0000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn upload_pack_accepts_gzip_body() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let gz = gzip(b"0000");
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/hello/git-upload-pack")
                    .header("content-type", "application/x-git-upload-pack-request")
                    .header("content-encoding", "gzip")
                    .body(Body::from(gz))
                    .unwrap(),
            )
            .await
            .unwrap();
        // Decoded and forwarded to git => streamed 200 (not 400/415/413).
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn upload_pack_corrupt_gzip_is_400() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/hello/git-upload-pack")
                    .header("content-type", "application/x-git-upload-pack-request")
                    .header("content-encoding", "gzip")
                    .body(Body::from(vec![0x1f, 0x8b, 0x08, 0x00, 0xde, 0xad])) // truncated gzip
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn upload_pack_oversized_gzip_is_413() {
        let tmp = tempfile::TempDir::new().unwrap();
        let app = app_with_seed(&tmp).await;
        // Decompresses to just over MAX_DECOMPRESSED (50 MiB) of zeros.
        let big = vec![0u8; (50 * 1024 * 1024) + 1];
        let gz = gzip(&big);
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/hello/git-upload-pack")
                    .header("content-type", "application/x-git-upload-pack-request")
                    .header("content-encoding", "gzip")
                    .body(Body::from(gz))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    async fn serve_seeded() -> (std::net::SocketAddr, tempfile::TempDir) {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let demo = state.db.create_user("demo", "demo@e.co", "p").await.unwrap();
        let hello = state
            .db
            .create_repo(demo.id, "hello", "public")
            .await
            .unwrap();
        seed(tmp.path(), hello.id);
        let app = crate::handlers::router(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (addr, tmp)
    }

    async fn clone_from(
        addr: std::net::SocketAddr,
        url_path: &str,
        dest: &std::path::Path,
    ) -> std::process::Output {
        tokio::process::Command::new("git")
            .arg("-c")
            .arg("http.sslVerify=false")
            .arg("clone")
            .arg(format!("http://{addr}{url_path}"))
            .arg(dest)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .await
            .unwrap()
    }

    /// Clone with Basic credentials in the URL. The username field is ignored;
    /// the token identifies the user.
    async fn clone_auth(
        addr: std::net::SocketAddr,
        userinfo: &str,
        url_path: &str,
        dest: &std::path::Path,
    ) -> std::process::Output {
        tokio::process::Command::new("git")
            .arg("clone")
            .arg(format!("http://{userinfo}@{addr}{url_path}"))
            .arg(dest)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn real_git_clone_succeeds() {
        let (addr, tmp) = serve_seeded().await;
        let dest = tmp.path().join("clone-plain");
        let out = clone_from(addr, "/demo/hello", &dest).await;
        assert!(
            out.status.success(),
            "clone failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let readme = std::fs::read_to_string(dest.join("README.md")).unwrap();
        assert_eq!(readme, "# hi\n");
    }

    #[tokio::test]
    async fn real_git_clone_with_git_suffix_succeeds() {
        let (addr, tmp) = serve_seeded().await;
        let dest = tmp.path().join("clone-suffix");
        let out = clone_from(addr, "/demo/hello.git", &dest).await;
        assert!(
            out.status.success(),
            "clone failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let readme = std::fs::read_to_string(dest.join("README.md")).unwrap();
        assert_eq!(readme, "# hi\n");
    }

    #[tokio::test]
    async fn receive_pack_post_requires_auth() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, _demo, _mal) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/hello/git-receive-pack")
                    .header("content-type", "application/x-git-receive-pack-request")
                    .body(Body::from("0000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn receive_pack_post_wrong_content_type_is_415() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, demo_tok, _mal) = push_fixture(&tmp, true).await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/hello/git-receive-pack")
                    .header("authorization", basic_header("demo", &demo_tok))
                    .header("content-type", "text/plain")
                    .body(Body::from("0000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    #[tokio::test]
    async fn receive_pack_post_missing_repo_create_off_is_404() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (app, demo_tok, _mal) = push_fixture(&tmp, false).await; // create disabled
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/demo/ghost/git-receive-pack")
                    .header("authorization", basic_header("demo", &demo_tok))
                    .header("content-type", "application/x-git-receive-pack-request")
                    .body(Body::from("0000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    /// Serve with push-create configurable; user "demo" holds a PAT. Returns
    /// (addr, tmp, demo_token, db).
    async fn serve_with_push(
        create: bool,
    ) -> (
        std::net::SocketAddr,
        tempfile::TempDir,
        String,
        std::sync::Arc<gitfee_db::Db>,
    ) {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig { create }).await;
        let demo = state
            .db
            .create_user("demo", "demo@e.co", "p")
            .await
            .unwrap();
        let (tok, _) = state.db.create_token(demo.id, "dev").await.unwrap();
        let db = state.db.clone();
        let app = crate::handlers::router(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (addr, tmp, tok, db)
    }

    /// Build a local non-bare repo with one commit on `main` at `dir`.
    async fn local_repo_with_commit(dir: &std::path::Path) {
        let git = |args: &[&str]| {
            let mut c = std::process::Command::new("git");
            c.arg("-C").arg(dir).args(args);
            c
        };
        std::fs::create_dir_all(dir).unwrap();
        assert!(
            std::process::Command::new("git")
                .arg("init")
                .arg("-b")
                .arg("main")
                .arg(dir)
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(dir.join("hello.txt"), b"hi from push\n").unwrap();
        assert!(git(&["add", "."]).status().unwrap().success());
        assert!(
            git(&[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@e.com",
                "commit",
                "-m",
                "pushed"
            ])
            .status()
            .unwrap()
            .success()
        );
    }

    async fn push_to(
        addr: std::net::SocketAddr,
        dir: &std::path::Path,
        userinfo: &str,
        url_path: &str,
    ) -> std::process::Output {
        tokio::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .arg("push")
            .arg(format!("http://{userinfo}@{addr}{url_path}"))
            .arg("main")
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn real_git_push_creates_repo_and_lands_ref() {
        let (addr, tmp, tok, db) = serve_with_push(true).await;
        let work = tmp.path().join("work");
        local_repo_with_commit(&work).await;

        let out = push_to(addr, &work, &format!("demo:{tok}"), "/demo/new.git").await;
        assert!(
            out.status.success(),
            "push failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        // Ref landed in the auto-created bare repo, which the row now names by id.
        let row = db
            .find_repo_visible_to("demo", "new", None)
            .await
            .unwrap()
            .unwrap()
            .0;
        let bare = Store::new(tmp.path()).path_for(row.id);
        let repo = git2::Repository::open_bare(&bare).unwrap();
        let commit = repo
            .find_reference("refs/heads/main")
            .unwrap()
            .peel_to_commit()
            .unwrap();
        assert_eq!(commit.summary().unwrap(), "pushed");
    }

    #[tokio::test]
    async fn real_git_push_bad_credentials_is_rejected() {
        let (addr, tmp, _tok, db) = serve_with_push(true).await;
        let work = tmp.path().join("work");
        local_repo_with_commit(&work).await;

        let out = push_to(addr, &work, "demo:gitfee_pat_garbage", "/demo/new.git").await;
        assert!(
            !out.status.success(),
            "push should have failed on bad creds"
        );
        // Auth is checked before create, so no repo was made: no row, and nothing
        // on disk at id 1 — the id the create would have taken in this empty db.
        assert!(db.find_repo_visible_to("demo", "new", None).await.unwrap().is_none());
        assert!(!Store::new(tmp.path()).path_for(1).exists());
    }

    #[tokio::test]
    async fn real_git_push_then_clone_roundtrip() {
        let (addr, tmp, tok, _db) = serve_with_push(true).await;
        let work = tmp.path().join("work");
        local_repo_with_commit(&work).await;
        let out = push_to(addr, &work, &format!("demo:{tok}"), "/demo/round.git").await;
        assert!(
            out.status.success(),
            "push failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        // Clone it back (anonymous read) and check the pushed file.
        let dest = tmp.path().join("clone-back");
        let out = clone_from(addr, "/demo/round", &dest).await;
        assert!(
            out.status.success(),
            "clone failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let content = std::fs::read_to_string(dest.join("hello.txt")).unwrap();
        assert_eq!(content, "hi from push\n");
    }

    #[tokio::test]
    async fn write_collaborator_clones_and_pushes_a_private_repo_over_http() {
        let (addr, tmp, _demo_tok, db) = serve_with_push(false).await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "secret", "private").await.unwrap();
        Store::new(tmp.path()).ensure_repo_path(repo.id).unwrap();
        let (bob_tok, _) = db.create_token(bob.id, "laptop").await.unwrap();
        let userinfo = format!("bob:{bob_tok}");

        // A valid token is not access: without a grant the repo is invisible.
        let dest = tmp.path().join("no-grant");
        let out = clone_auth(addr, &userinfo, "/alice/secret", &dest).await;
        assert!(!out.status.success(), "cloned a private repo without a grant");

        db.upsert_collaborator(&repo, bob.id, gitfee_db::Access::Write)
            .await
            .unwrap();

        let dest = tmp.path().join("granted");
        let out = clone_auth(addr, &userinfo, "/alice/secret", &dest).await;
        assert!(
            out.status.success(),
            "clone failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let work = tmp.path().join("work");
        local_repo_with_commit(&work).await;
        let out = push_to(addr, &work, &userinfo, "/alice/secret").await;
        assert!(
            out.status.success(),
            "push failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        // Revocation takes effect on the next request, with no restart.
        db.remove_collaborator(repo.id, bob.id).await.unwrap();
        let dest = tmp.path().join("revoked");
        let out = clone_auth(addr, &userinfo, "/alice/secret", &dest).await;
        assert!(!out.status.success(), "revoked collaborator still cloned");
    }

    #[tokio::test]
    async fn read_collaborator_clones_but_cannot_push_over_http() {
        let (addr, tmp, _demo_tok, db) = serve_with_push(false).await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "secret", "private").await.unwrap();
        Store::new(tmp.path()).ensure_repo_path(repo.id).unwrap();
        let (bob_tok, _) = db.create_token(bob.id, "laptop").await.unwrap();
        let userinfo = format!("bob:{bob_tok}");
        db.upsert_collaborator(&repo, bob.id, gitfee_db::Access::Read)
            .await
            .unwrap();

        let dest = tmp.path().join("reader");
        let out = clone_auth(addr, &userinfo, "/alice/secret", &dest).await;
        assert!(out.status.success(), "read collaborator could not clone");

        let work = tmp.path().join("work");
        local_repo_with_commit(&work).await;
        let out = push_to(addr, &work, &userinfo, "/alice/secret").await;
        assert!(!out.status.success(), "read collaborator pushed");
    }
}
