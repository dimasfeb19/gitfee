use crate::error::ApiError;
use crate::git_http::{check_push_auth, PushConfig};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::{get, put}};
use gitfee_db::{Db, SessionStore};
use gitfee_git::{BlobContent, CommitDetail, CommitInfo, GitError, RepoRef, RepoSummary, Store, TreeEntry};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct WebCommitConfig {
    pub name: String,
    pub email: String,
}

#[cfg(test)]
impl WebCommitConfig {
    pub fn test() -> Self {
        WebCommitConfig { name: "gitfee-web".into(), email: "web@gitfee.local".into() }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<Store>,
    pub push: PushConfig,
    pub web_commit: WebCommitConfig,
    // wired here, read by auth handlers starting next task
    #[allow(dead_code)]
    pub db: Arc<Db>,
    #[allow(dead_code)]
    pub sessions: Arc<dyn SessionStore>,
    #[allow(dead_code)]
    pub session_ttl: i64,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/repos", get(list_repos))
        .route("/api/repos/{owner}/{repo}", get(repo_summary))
        .route("/api/repos/{owner}/{repo}/tree/{ref}", get(tree_root))
        .route("/api/repos/{owner}/{repo}/tree/{ref}/{*path}", get(tree_path))
        .route("/api/repos/{owner}/{repo}/blob/{ref}/{*path}", get(blob))
        .route("/api/repos/{owner}/{repo}/commits/{ref}", get(commits))
        .route("/api/repos/{owner}/{repo}/commit/{sha}", get(commit_detail))
        .route("/api/repos/{owner}/{repo}/contents/{ref}/{*path}", put(put_contents))
        .merge(crate::git_http::routes())
        .with_state(state)
}

#[derive(Deserialize)]
pub struct Pagination {
    #[serde(default = "default_page")]
    pub page: usize,
    #[serde(default = "default_per_page")]
    pub per_page: usize,
}

fn default_page() -> usize {
    1
}
fn default_per_page() -> usize {
    30
}

async fn list_repos(State(state): State<AppState>) -> Result<Json<Vec<RepoRef>>, ApiError> {
    let repos = state.store.list_repos()?;
    Ok(Json(repos))
}

async fn repo_summary(
    State(state): State<AppState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<Json<RepoSummary>, ApiError> {
    let r = state.store.open(&owner, &repo)?;
    Ok(Json(r.summary()?))
}

async fn tree_root(
    State(state): State<AppState>,
    Path((owner, repo, r#ref)): Path<(String, String, String)>,
) -> Result<Json<Vec<TreeEntry>>, ApiError> {
    let r = state.store.open(&owner, &repo)?;
    Ok(Json(r.tree(&r#ref, "")?))
}

async fn tree_path(
    State(state): State<AppState>,
    Path((owner, repo, r#ref, path)): Path<(String, String, String, String)>,
) -> Result<Json<Vec<TreeEntry>>, ApiError> {
    let r = state.store.open(&owner, &repo)?;
    Ok(Json(r.tree(&r#ref, &path)?))
}

async fn blob(
    State(state): State<AppState>,
    Path((owner, repo, r#ref, path)): Path<(String, String, String, String)>,
) -> Result<Json<BlobContent>, ApiError> {
    let r = state.store.open(&owner, &repo)?;
    Ok(Json(r.blob(&r#ref, &path)?))
}

async fn commits(
    State(state): State<AppState>,
    Path((owner, repo, r#ref)): Path<(String, String, String)>,
    Query(p): Query<Pagination>,
) -> Result<Json<Vec<CommitInfo>>, ApiError> {
    let r = state.store.open(&owner, &repo)?;
    let per_page = p.per_page.clamp(1, 100);
    Ok(Json(r.commits(&r#ref, p.page.max(1), per_page)?))
}

async fn commit_detail(
    State(state): State<AppState>,
    Path((owner, repo, sha)): Path<(String, String, String)>,
) -> Result<Json<CommitDetail>, ApiError> {
    let r = state.store.open(&owner, &repo)?;
    Ok(Json(r.commit_detail(&sha)?))
}

#[derive(Deserialize)]
struct CommitFileRequest {
    message: String,
    content: String,
    #[serde(default)]
    base_sha: Option<String>,
    #[serde(default)]
    from_path: Option<String>,
}

fn commit_error(code: StatusCode, slug: &str) -> Response {
    (code, Json(json!({ "error": slug }))).into_response()
}

async fn put_contents(
    State(state): State<AppState>,
    Path((owner, repo, r#ref, path)): Path<(String, String, String, String)>,
    headers: HeaderMap,
    Json(req): Json<CommitFileRequest>,
) -> Response {
    if let Err(resp) = check_push_auth(&state.push, &headers) {
        return resp;
    }
    let opened = match state.store.open(&owner, &repo) {
        Ok(r) => r,
        Err(_) => return commit_error(StatusCode::NOT_FOUND, "repo_not_found"),
    };
    let created = req.base_sha.is_none();
    match opened.commit_file(
        &r#ref,
        &path,
        req.from_path.as_deref(),
        req.content.as_bytes(),
        req.base_sha.as_deref(),
        &req.message,
        &state.web_commit.name,
        &state.web_commit.email,
    ) {
        Ok(sha) => {
            let code = if created { StatusCode::CREATED } else { StatusCode::OK };
            (code, Json(json!({ "sha": sha, "path": path }))).into_response()
        }
        Err(GitError::Conflict) => commit_error(StatusCode::CONFLICT, "conflict"),
        Err(GitError::PathNotFound | GitError::RefNotFound | GitError::RepoNotFound) => {
            commit_error(StatusCode::NOT_FOUND, "not_found")
        }
        Err(GitError::InvalidName) => commit_error(StatusCode::BAD_REQUEST, "invalid_name"),
        Err(_) => commit_error(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

#[cfg(test)]
pub(crate) async fn test_app_state(store: Store, push: PushConfig) -> AppState {
    let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
    let sessions = Arc::new(gitfee_db::SqlSessions::new(&db));
    AppState {
        store: Arc::new(store),
        push,
        web_commit: WebCommitConfig::test(),
        db,
        sessions,
        session_ttl: 3600,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn seed(root: &std::path::Path, owner: &str, name: &str) {
        let path = root.join(owner).join(format!("{name}.git"));
        std::fs::create_dir_all(&path).unwrap();
        git2::Repository::init_bare(&path).unwrap();
    }

    #[tokio::test]
    async fn get_repos_returns_seeded_list() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed(tmp.path(), "alice", "beta");
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;

        let res = router(state)
            .oneshot(Request::builder().uri("/api/repos").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json[0]["owner"], "alice");
        assert_eq!(json[0]["name"], "beta");
    }

    fn seed_with_commit(root: &std::path::Path, owner: &str, name: &str) {
        let path = root.join(owner).join(format!("{name}.git"));
        std::fs::create_dir_all(&path).unwrap();
        let repo = git2::Repository::init_bare(&path).unwrap();
        repo.set_head("refs/heads/main").unwrap();
        let sig = git2::Signature::new(
            "T", "t@e.com", &git2::Time::new(1_700_000_000, 0),
        ).unwrap();
        let readme = repo.blob(b"# hi\n").unwrap();
        let mut tb = repo.treebuilder(None).unwrap();
        tb.insert("README.md", readme, git2::FileMode::Blob.into()).unwrap();
        let tree = repo.find_tree(tb.write().unwrap()).unwrap();
        repo.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[]).unwrap();
    }

    async fn get(app: Router, uri: &str) -> (StatusCode, serde_json::Value) {
        let res = app
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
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
    async fn summary_tree_blob_commits_endpoints() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), "alice", "beta");
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let app = || router(state.clone());

        let (s, j) = get(app(), "/api/repos/alice/beta").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["default_branch"], "main");

        let (s, j) = get(app(), "/api/repos/alice/beta/tree/main").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j[0]["name"], "README.md");

        let (s, j) = get(app(), "/api/repos/alice/beta/blob/main/README.md").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["content"], "# hi\n");

        let (s, j) = get(app(), "/api/repos/alice/beta/commits/main").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j[0]["message"], "init");

        let (s, _) = get(app(), "/api/repos/alice/ghost").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn error_body_is_json() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;

        let (s, j) = get(router(state), "/api/repos/alice/ghost").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert_eq!(j["error"], "repo_not_found");
        assert!(j["message"].as_str().is_some_and(|m| !m.is_empty()));
    }

    #[tokio::test]
    async fn commit_detail_endpoint() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), "alice", "beta");
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;

        // resolve the commit sha via the commits endpoint
        let (_s, list) = get(router(state.clone()), "/api/repos/alice/beta/commits/main").await;
        let sha = list[0]["sha"].as_str().unwrap().to_string();

        let (s, j) = get(router(state.clone()), &format!("/api/repos/alice/beta/commit/{sha}")).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["message"], "init");
        assert_eq!(j["files"][0]["path"], "README.md");
        assert_eq!(j["files"][0]["status"], "added");

        let (s, _) = get(router(state), "/api/repos/alice/beta/commit/deadbeef").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    async fn put_json(app: Router, uri: &str, auth: Option<&str>, body: serde_json::Value) -> StatusCode {
        let mut req = Request::builder().method("PUT").uri(uri).header("content-type", "application/json");
        if let Some(a) = auth {
            use base64::{Engine, engine::general_purpose::STANDARD};
            req = req.header("authorization", format!("Basic {}", STANDARD.encode(a)));
        }
        let res = app
            .oneshot(req.body(Body::from(serde_json::to_vec(&body).unwrap())).unwrap())
            .await
            .unwrap();
        res.status()
    }

    async fn writable_state(root: &std::path::Path) -> AppState {
        test_app_state(Store::new(root), PushConfig { user: "u".into(), token: "t".into(), create: false }).await
    }

    #[tokio::test]
    async fn put_contents_requires_auth() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), "alice", "beta");
        let state = writable_state(tmp.path()).await;
        let uri = "/api/repos/alice/beta/contents/main/new.txt";
        let body = serde_json::json!({ "message": "m", "content": "hi\n" });
        assert_eq!(put_json(router(state.clone()), uri, None, body.clone()).await, StatusCode::UNAUTHORIZED);
        assert_eq!(put_json(router(state.clone()), uri, Some("u:wrong"), body).await, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn put_contents_creates_and_updates() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), "alice", "beta");
        let state = writable_state(tmp.path()).await;
        let create = serde_json::json!({ "message": "add", "content": "hi\n" });
        assert_eq!(
            put_json(router(state.clone()), "/api/repos/alice/beta/contents/main/new.txt", Some("u:t"), create).await,
            StatusCode::CREATED
        );
        // creating over an existing path conflicts
        let dup = serde_json::json!({ "message": "again", "content": "x" });
        assert_eq!(
            put_json(router(state.clone()), "/api/repos/alice/beta/contents/main/new.txt", Some("u:t"), dup).await,
            StatusCode::CONFLICT
        );
    }

    #[tokio::test]
    async fn put_contents_disabled_push_is_forbidden() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), "alice", "beta");
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let body = serde_json::json!({ "message": "m", "content": "hi\n" });
        assert_eq!(
            put_json(router(state), "/api/repos/alice/beta/contents/main/x.txt", Some("git:"), body).await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn app_state_db_roundtrips() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let u = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        assert_eq!(state.db.find_user(u.id).await.unwrap().unwrap().username, "alice");
    }
}
