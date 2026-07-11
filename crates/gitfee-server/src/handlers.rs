use crate::access::{OwnerRepo, ReadableRepo};
use crate::auth::{db_error_response, AuthUser, OptionalUser};
use crate::error::ApiError;
use crate::git_http::PushConfig;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::{get, put}};
use gitfee_db::{Access, Db, SessionStore};
use gitfee_git::{BlobContent, CommitDetail, CommitInfo, GitError, Store, TreeEntry};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

/// The listing shape the web app reads. Owner and name live in the database,
/// so the DTO does too.
#[derive(Serialize)]
struct RepoRef {
    owner: String,
    name: String,
}

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<Store>,
    pub push: PushConfig,
    pub db: Arc<Db>,
    pub sessions: Arc<dyn SessionStore>,
    pub session_ttl: i64,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/repos", get(list_repos).post(create_repo))
        .route("/api/repos/{owner}/{repo}", get(repo_summary).delete(delete_repo))
        .route("/api/repos/{owner}/{repo}/tree/{ref}", get(tree_root))
        .route("/api/repos/{owner}/{repo}/tree/{ref}/{*path}", get(tree_path))
        .route("/api/repos/{owner}/{repo}/blob/{ref}/{*path}", get(blob))
        .route("/api/repos/{owner}/{repo}/commits/{ref}", get(commits))
        .route("/api/repos/{owner}/{repo}/commit/{sha}", get(commit_detail))
        .route("/api/repos/{owner}/{repo}/contents/{ref}/{*path}", put(put_contents))
        .merge(crate::auth::routes())
        .merge(crate::collab::routes())
        .merge(crate::git_http::routes())
        .merge(crate::transfer::routes())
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

async fn list_repos(State(state): State<AppState>, OptionalUser(viewer): OptionalUser) -> Response {
    match state.db.list_repos_visible_to(viewer.map(|u| u.id)).await {
        Ok(rows) => {
            let refs: Vec<RepoRef> = rows
                .into_iter()
                .map(|r| RepoRef { owner: r.owner, name: r.name })
                .collect();
            (StatusCode::OK, Json(refs)).into_response()
        }
        Err(_) => commit_error(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

async fn repo_summary(State(state): State<AppState>, ReadableRepo { repo, access }: ReadableRepo) -> Response {
    match state.store.open(repo.id).and_then(|r| r.summary()) {
        Ok(s) => {
            let mut body = match serde_json::to_value(s) {
                Ok(v) => v,
                Err(_) => return commit_error(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
            };
            if let Some(obj) = body.as_object_mut() {
                // The git layer no longer knows these; the row does.
                obj.insert("owner".into(), json!(repo.owner));
                obj.insert("name".into(), json!(repo.name));
                obj.insert("viewer_access".into(), json!(access.as_role_str()));
            }
            (StatusCode::OK, Json(body)).into_response()
        }
        Err(e) => ApiError(e).into_response(),
    }
}

#[derive(Deserialize)]
struct CreateRepoRequest {
    name: String,
    #[serde(default)]
    visibility: Option<String>,
}

async fn create_repo(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateRepoRequest>,
) -> Response {
    let visibility = req.visibility.as_deref().unwrap_or("public");
    let repo = match state.db.create_repo(user.0.id, &req.name, visibility).await {
        Ok(r) => r,
        Err(e) => return db_error_response(&e),
    };
    if state.store.ensure_repo_path(repo.id).is_err() {
        // roll back the row so a failed disk init leaves no orphan repo
        let _ = state.db.delete_repo(repo.id).await;
        return commit_error(StatusCode::INTERNAL_SERVER_ERROR, "internal");
    }
    (StatusCode::CREATED, Json(json!({ "owner": repo.owner, "name": repo.name }))).into_response()
}

async fn tree_root(
    State(state): State<AppState>,
    ReadableRepo { repo, .. }: ReadableRepo,
    Path((_, _, r#ref)): Path<(String, String, String)>,
) -> Result<Json<Vec<TreeEntry>>, ApiError> {
    let r = state.store.open(repo.id)?;
    Ok(Json(r.tree(&r#ref, "")?))
}

async fn tree_path(
    State(state): State<AppState>,
    ReadableRepo { repo, .. }: ReadableRepo,
    Path((_, _, r#ref, path)): Path<(String, String, String, String)>,
) -> Result<Json<Vec<TreeEntry>>, ApiError> {
    let r = state.store.open(repo.id)?;
    Ok(Json(r.tree(&r#ref, &path)?))
}

async fn blob(
    State(state): State<AppState>,
    ReadableRepo { repo, .. }: ReadableRepo,
    Path((_, _, r#ref, path)): Path<(String, String, String, String)>,
) -> Result<Json<BlobContent>, ApiError> {
    let r = state.store.open(repo.id)?;
    Ok(Json(r.blob(&r#ref, &path)?))
}

async fn commits(
    State(state): State<AppState>,
    ReadableRepo { repo, .. }: ReadableRepo,
    Path((_, _, r#ref)): Path<(String, String, String)>,
    Query(p): Query<Pagination>,
) -> Result<Json<Vec<CommitInfo>>, ApiError> {
    let r = state.store.open(repo.id)?;
    let per_page = p.per_page.clamp(1, 100);
    Ok(Json(r.commits(&r#ref, p.page.max(1), per_page)?))
}

async fn commit_detail(
    State(state): State<AppState>,
    ReadableRepo { repo, .. }: ReadableRepo,
    Path((_, _, sha)): Path<(String, String, String)>,
) -> Result<Json<CommitDetail>, ApiError> {
    let r = state.store.open(repo.id)?;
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
    user: AuthUser,
    Json(req): Json<CommitFileRequest>,
) -> Response {
    let (repo_row, access) = match state.db.find_repo_visible_to(&owner, &repo, Some(user.0.id)).await {
        Ok(Some(pair)) => pair,
        Ok(None) => return commit_error(StatusCode::NOT_FOUND, "repo_not_found"),
        Err(_) => return commit_error(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    if access < Access::Read {
        return commit_error(StatusCode::NOT_FOUND, "repo_not_found");
    }
    if access < Access::Write {
        return commit_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let opened = match state.store.open(repo_row.id) {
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
        &user.0.username,
        &user.0.email,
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

async fn delete_repo(State(state): State<AppState>, OwnerRepo(repo): OwnerRepo) -> Response {
    if state.db.delete_repo(repo.id).await.is_err() {
        return commit_error(StatusCode::INTERNAL_SERVER_ERROR, "internal");
    }
    // The row is gone, so the repo is already unreachable. If the directory
    // survives it is an orphan: invisible, and its id is never reused, because
    // repos.id is an autoincrement. The other order fails far worse - a row
    // pointing at a directory that no longer exists 500s on every request.
    if let Err(e) = state.store.remove(repo.id) {
        eprintln!("gitfee: repo {} row deleted but its directory remains: {e}", repo.id);
    }
    StatusCode::NO_CONTENT.into_response()
}

#[cfg(test)]
pub(crate) async fn test_app_state(store: Store, push: PushConfig) -> AppState {
    let db = Arc::new(Db::connect("sqlite::memory:").await.unwrap());
    let sessions = Arc::new(gitfee_db::SqlSessions::new(&db));
    AppState {
        store: Arc::new(store),
        push,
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
    use tempfile::TempDir;
    use tower::ServiceExt;

    fn seed_with_commit(root: &std::path::Path, repo_id: i64) {
        let path = Store::new(root).ensure_repo_path(repo_id).unwrap();
        let repo = git2::Repository::open_bare(&path).unwrap();
        repo.set_head("refs/heads/main").unwrap();
        let sig = git2::Signature::new(
            "T", "t@e.com", &git2::Time::new(1_700_000_000, 0),
        ).unwrap();
        let readme = repo.blob(b"# hi\n").unwrap();
        let nested = repo.blob(b"nested\n").unwrap();
        let mut sub = repo.treebuilder(None).unwrap();
        sub.insert("nested.md", nested, git2::FileMode::Blob.into()).unwrap();
        let subtree = sub.write().unwrap();
        let mut tb = repo.treebuilder(None).unwrap();
        tb.insert("README.md", readme, git2::FileMode::Blob.into()).unwrap();
        tb.insert("dir", subtree, git2::FileMode::Tree.into()).unwrap();
        let tree = repo.find_tree(tb.write().unwrap()).unwrap();
        repo.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[]).unwrap();
    }

    async fn ensure_user(state: &AppState, name: &str) -> gitfee_db::User {
        if let Some(u) = state.db.find_user_by_name(name).await.unwrap() {
            return u;
        }
        state
            .db
            .create_user(name, &format!("{name}@e.co"), "p")
            .await
            .unwrap()
    }

    /// Bare repo on disk plus the `repos` row that now gates reading it.
    async fn seed_repo(
        state: &AppState,
        root: &std::path::Path,
        owner: &str,
        name: &str,
        visibility: &str,
    ) {
        let u = ensure_user(state, owner).await;
        let repo = state.db.create_repo(u.id, name, visibility).await.unwrap();
        seed_with_commit(root, repo.id);
    }

    async fn get_as(app: Router, uri: &str, bearer: Option<&str>) -> StatusCode {
        let mut req = Request::builder().method("GET").uri(uri);
        if let Some(t) = bearer {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        app.oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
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

    async fn get_json_as(app: Router, uri: &str, bearer: &str) -> (StatusCode, serde_json::Value) {
        let res = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header("authorization", format!("Bearer {bearer}"))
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

    async fn delete_repo_req(
        state: &AppState,
        owner: &str,
        repo: &str,
        token: Option<&str>,
    ) -> Response {
        let mut req = Request::builder()
            .method("DELETE")
            .uri(format!("/api/repos/{owner}/{repo}"));
        if let Some(t) = token {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        router(state.clone())
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    async fn body_bytes(res: Response) -> Vec<u8> {
        res.into_body().collect().await.unwrap().to_bytes().to_vec()
    }

    #[tokio::test]
    async fn private_repo_reads_are_gated_on_every_endpoint() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "secret", "private").await;
        seed_repo(&state, tmp.path(), "alice", "open", "public").await;

        let alice = state.db.find_user_by_name("alice").await.unwrap().unwrap();
        let owner_session = state.sessions.create(alice.id, 3600).await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_session = state.sessions.create(bob.id, 3600).await.unwrap();

        let app = || router(state.clone());

        let endpoints = [
            "/api/repos/alice/secret",
            "/api/repos/alice/secret/tree/main",
            "/api/repos/alice/secret/tree/main/dir",
            "/api/repos/alice/secret/blob/main/README.md",
            "/api/repos/alice/secret/commits/main",
        ];
        for uri in endpoints {
            assert_eq!(get_as(app(), uri, None).await, StatusCode::NOT_FOUND, "anon {uri}");
            assert_eq!(
                get_as(app(), uri, Some(&bob_session)).await,
                StatusCode::NOT_FOUND,
                "bob {uri}"
            );
            assert_eq!(
                get_as(app(), uri, Some(&owner_session)).await,
                StatusCode::OK,
                "owner {uri}"
            );
        }

        // A public repo stays anonymously readable.
        assert_eq!(
            get_as(app(), "/api/repos/alice/open", None).await,
            StatusCode::OK
        );
        // A repo with no row is unreadable even though it sits on disk.
        seed_with_commit(tmp.path(), 999);
        assert_eq!(
            get_as(app(), "/api/repos/alice/orphan", None).await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn listing_hides_private_repos_from_strangers() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "secret", "private").await;
        seed_repo(&state, tmp.path(), "alice", "open", "public").await;
        let alice = state.db.find_user_by_name("alice").await.unwrap().unwrap();
        let session = state.sessions.create(alice.id, 3600).await.unwrap();

        let (s, j) = get(router(state.clone()), "/api/repos").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j.as_array().unwrap().len(), 1);

        let res = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/repos")
                    .header("authorization", format!("Bearer {session}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let j: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(j.as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn summary_tree_blob_commits_endpoints() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "beta", "public").await;
        let app = || router(state.clone());

        let (s, j) = get(app(), "/api/repos/alice/beta").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["default_branch"], "main");

        let (s, j) = get(app(), "/api/repos/alice/beta/tree/main").await;
        assert_eq!(s, StatusCode::OK);
        assert!(j.as_array().unwrap().iter().any(|e| e["name"] == "README.md"));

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

    async fn post_json(app: Router, uri: &str, bearer: Option<&str>, body: serde_json::Value) -> (StatusCode, serde_json::Value) {
        let mut req = Request::builder().method("POST").uri(uri).header("content-type", "application/json");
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
    async fn list_repos_returns_exactly_the_db_rows() {
        // The endpoint reads state.db.list_repos_visible_to exclusively, so
        // there is no path by which an on-disk-only repo could appear here;
        // this only pins down that the response mirrors the db rows.
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "beta", "public").await;

        let (s, j) = get(router(state), "/api/repos").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j.as_array().unwrap().len(), 1);
        assert_eq!(j[0]["owner"], "alice");
        assert_eq!(j[0]["name"], "beta");
    }

    #[tokio::test]
    async fn summary_requires_db_row() {
        let tmp = tempfile::TempDir::new().unwrap();
        // the first repo the fresh in-memory db creates below gets id 1
        seed_with_commit(tmp.path(), 1);
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        // on disk but no DB row -> 404
        let (s, _) = get(router(state.clone()), "/api/repos/alice/beta").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        // add the DB row -> 200
        let u = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        state.db.create_repo(u.id, "beta", "public").await.unwrap();
        let (s, j) = get(router(state), "/api/repos/alice/beta").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["default_branch"], "main");
        // owner/name come from the db row, hand-inserted alongside the git
        // layer's summary(); nothing else in this response would catch their
        // loss, so pin them down explicitly.
        assert_eq!(j["owner"], "alice");
        assert_eq!(j["name"], "beta");
    }

    #[tokio::test]
    async fn create_repo_makes_db_row_and_disk_repo() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let u = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let token = state.sessions.create(u.id, 3600).await.unwrap();

        let (s, j) = post_json(router(state.clone()), "/api/repos", Some(&token), serde_json::json!({"name":"beta"})).await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(j["owner"], "alice");
        assert_eq!(j["name"], "beta");
        assert!(state.db.find_repo_visible_to("alice", "beta", None).await.unwrap().is_some());
        assert!(state.store.open(1).is_ok());

        // second create of the same name -> 409
        let (s, _) = post_json(router(state.clone()), "/api/repos", Some(&token), serde_json::json!({"name":"beta"})).await;
        assert_eq!(s, StatusCode::CONFLICT);
        // unauthenticated -> 401
        let (s, _) = post_json(router(state), "/api/repos", None, serde_json::json!({"name":"x"})).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn commit_detail_endpoint() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "beta", "public").await;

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

    async fn put_json(app: Router, uri: &str, bearer: Option<&str>, body: serde_json::Value) -> StatusCode {
        put_full(app, uri, bearer, body).await.0
    }

    async fn put_full(app: Router, uri: &str, bearer: Option<&str>, body: serde_json::Value) -> (StatusCode, Vec<u8>) {
        let mut req = Request::builder().method("PUT").uri(uri).header("content-type", "application/json");
        if let Some(t) = bearer {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        let res = app.oneshot(req.body(Body::from(serde_json::to_vec(&body).unwrap())).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, bytes)
    }

    // builds state with alice owning an on-disk `alice/beta` repo, and returns her token
    async fn owner_state(root: &std::path::Path) -> (AppState, String) {
        let state = test_app_state(Store::new(root), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        state.db.create_repo(alice.id, "beta", "public").await.unwrap();
        let token = state.sessions.create(alice.id, 3600).await.unwrap();
        (state, token)
    }

    #[tokio::test]
    async fn put_contents_requires_auth() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), 1); // owner_state below creates alice/beta as repo id 1
        let (state, _token) = owner_state(tmp.path()).await;
        let uri = "/api/repos/alice/beta/contents/main/new.txt";
        let body = serde_json::json!({ "message": "m", "content": "hi\n" });
        assert_eq!(put_json(router(state.clone()), uri, None, body.clone()).await, StatusCode::UNAUTHORIZED);
        assert_eq!(put_json(router(state), uri, Some("not-a-token"), body).await, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn put_contents_forbidden_for_non_owner() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), 1); // owner_state below creates alice/beta as repo id 1
        let (state, _alice_token) = owner_state(tmp.path()).await;
        // bob is a valid session but does not own alice/beta
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_token = state.sessions.create(bob.id, 3600).await.unwrap();
        let body = serde_json::json!({ "message": "m", "content": "hi\n" });
        assert_eq!(
            put_json(router(state), "/api/repos/alice/beta/contents/main/new.txt", Some(&bob_token), body).await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn put_contents_private_repo_is_indistinguishable_from_missing() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "secret", "private").await;
        // bob is a valid session who cannot read alice/secret
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_token = state.sessions.create(bob.id, 3600).await.unwrap();
        let body = serde_json::json!({ "message": "m", "content": "hi\n" });

        let private = put_full(
            router(state.clone()),
            "/api/repos/alice/secret/contents/main/new.txt",
            Some(&bob_token),
            body.clone(),
        )
        .await;
        let missing = put_full(
            router(state),
            "/api/repos/alice/ghost/contents/main/new.txt",
            Some(&bob_token),
            body,
        )
        .await;

        assert_eq!(private.0, StatusCode::NOT_FOUND);
        assert_eq!(private, missing);
    }

    #[tokio::test]
    async fn put_contents_owner_creates_then_conflicts() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), 1); // owner_state below creates alice/beta as repo id 1
        let (state, token) = owner_state(tmp.path()).await;
        let create = serde_json::json!({ "message": "add", "content": "hi\n" });
        assert_eq!(
            put_json(router(state.clone()), "/api/repos/alice/beta/contents/main/new.txt", Some(&token), create).await,
            StatusCode::CREATED
        );
        // the commit is attributed to the session user, not a shared web author
        let git = git2::Repository::open_bare(Store::new(tmp.path()).path_for(1)).unwrap();
        let head = git.head().unwrap().peel_to_commit().unwrap();
        assert_eq!(head.author().name().unwrap(), "alice");
        assert_eq!(head.author().email().unwrap(), "a@e.co");
        let dup = serde_json::json!({ "message": "again", "content": "x" });
        assert_eq!(
            put_json(router(state), "/api/repos/alice/beta/contents/main/new.txt", Some(&token), dup).await,
            StatusCode::CONFLICT
        );
    }

    #[tokio::test]
    async fn write_collaborator_may_commit_to_a_private_repo() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "secret", "private").await;
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_session = state.sessions.create(bob.id, 3600).await.unwrap();

        let (repo, _) = state
            .db
            .find_repo_visible_to("alice", "secret", None)
            .await
            .unwrap()
            .unwrap();
        state
            .db
            .upsert_collaborator(&repo, bob.id, Access::Write)
            .await
            .unwrap();

        let status = put_json(
            router(state.clone()),
            "/api/repos/alice/secret/contents/main/new.txt",
            Some(&bob_session),
            serde_json::json!({ "content": "hi\n", "message": "add" }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[tokio::test]
    async fn read_collaborator_may_not_commit() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "secret", "private").await;
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_session = state.sessions.create(bob.id, 3600).await.unwrap();

        let (repo, _) = state
            .db
            .find_repo_visible_to("alice", "secret", None)
            .await
            .unwrap()
            .unwrap();
        state
            .db
            .upsert_collaborator(&repo, bob.id, Access::Read)
            .await
            .unwrap();

        let status = put_json(
            router(state.clone()),
            "/api/repos/alice/secret/contents/main/new.txt",
            Some(&bob_session),
            serde_json::json!({ "content": "hi\n", "message": "add" }),
        )
        .await;
        // Bob can see the repo, so its existence is not a secret from him.
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn read_collaborator_may_read_a_private_repo() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "secret", "private").await;
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_session = state.sessions.create(bob.id, 3600).await.unwrap();

        let uri = "/api/repos/alice/secret";
        assert_eq!(
            get_as(router(state.clone()), uri, Some(&bob_session)).await,
            StatusCode::NOT_FOUND
        );

        let (repo, _) = state
            .db
            .find_repo_visible_to("alice", "secret", None)
            .await
            .unwrap()
            .unwrap();
        state
            .db
            .upsert_collaborator(&repo, bob.id, Access::Read)
            .await
            .unwrap();

        assert_eq!(
            get_as(router(state.clone()), uri, Some(&bob_session)).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn summary_reports_the_viewers_access() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        seed_repo(&state, tmp.path(), "alice", "open", "public").await;
        let alice = state.db.find_user_by_name("alice").await.unwrap().unwrap();
        let owner_session = state.sessions.create(alice.id, 3600).await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let bob_session = state.sessions.create(bob.id, 3600).await.unwrap();

        // `ReadableRepo` only exists at `>= Read`, so `viewer_access` is never
        // null on a served summary.
        let (_, body) = get(router(state.clone()), "/api/repos/alice/open").await;
        assert_eq!(body["viewer_access"], serde_json::json!("read"));

        let (_, body) = get_json_as(router(state.clone()), "/api/repos/alice/open", &bob_session).await;
        assert_eq!(body["viewer_access"], serde_json::json!("read"));

        let (_, body) = get_json_as(router(state.clone()), "/api/repos/alice/open", &owner_session).await;
        assert_eq!(body["viewer_access"], serde_json::json!("owner"));
    }

    #[tokio::test]
    async fn app_state_db_roundtrips() {
        let tmp = tempfile::TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let u = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        assert_eq!(state.db.find_user(u.id).await.unwrap().unwrap().username, "alice");
    }

    #[tokio::test]
    async fn only_the_owner_may_delete_a_repo() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        state.store.ensure_repo_path(repo.id).unwrap();

        // An admin collaborator is the case this whole slice exists for.
        state.db.upsert_collaborator(&repo, bob.id, Access::Admin).await.unwrap();
        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let res = delete_repo_req(&state, "alice", "site", Some(&bob_tok)).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        // And it really is still there.
        assert!(state.db.find_repo_visible_to("alice", "site", Some(alice.id)).await.unwrap().is_some());
        assert!(state.store.open(repo.id).is_ok());

        let alice_tok = state.sessions.create(alice.id, 3600).await.unwrap();
        let res = delete_repo_req(&state, "alice", "site", Some(&alice_tok)).await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        assert!(state.db.find_repo_visible_to("alice", "site", Some(alice.id)).await.unwrap().is_none());
        assert!(matches!(state.store.open(repo.id), Err(gitfee_git::GitError::RepoNotFound)));
    }

    #[tokio::test]
    async fn deleting_a_private_repo_you_cannot_read_is_404_not_403() {
        // A 403 would confirm the repo exists. Denial and absence must look the
        // same to anyone who cannot read it.
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "vault", "private").await.unwrap();
        state.store.ensure_repo_path(repo.id).unwrap();

        let bob_tok = state.sessions.create(bob.id, 3600).await.unwrap();
        let denied = delete_repo_req(&state, "alice", "vault", Some(&bob_tok)).await;
        let absent = delete_repo_req(&state, "alice", "ghost", Some(&bob_tok)).await;
        assert_eq!(denied.status(), StatusCode::NOT_FOUND);
        assert_eq!(absent.status(), StatusCode::NOT_FOUND);
        assert_eq!(body_bytes(denied).await, body_bytes(absent).await);
    }

    #[tokio::test]
    async fn delete_reaps_collaborator_grants() {
        let tmp = TempDir::new().unwrap();
        let state = test_app_state(Store::new(tmp.path()), PushConfig::disabled()).await;
        let alice = state.db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = state.db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = state.db.create_repo(alice.id, "site", "public").await.unwrap();
        state.store.ensure_repo_path(repo.id).unwrap();
        state.db.upsert_collaborator(&repo, bob.id, Access::Write).await.unwrap();
        assert_eq!(state.db.list_collaborators(repo.id).await.unwrap().len(), 1);

        let alice_tok = state.sessions.create(alice.id, 3600).await.unwrap();
        let res = delete_repo_req(&state, "alice", "site", Some(&alice_tok)).await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        // ON DELETE CASCADE on collaborators.repo_id, which only fires because
        // Db::connect sets PRAGMA foreign_keys=ON.
        assert!(state.db.list_collaborators(repo.id).await.unwrap().is_empty());
    }
}
