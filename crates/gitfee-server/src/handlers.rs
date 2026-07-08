use crate::error::ApiError;
use crate::git_http::PushConfig;
use axum::extract::{Path, Query, State};
use axum::{Json, Router, routing::get};
use gitfee_git::{BlobContent, CommitDetail, CommitInfo, RepoRef, RepoSummary, Store, TreeEntry};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<Store>,
    pub push: PushConfig,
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
        let state = AppState { store: Arc::new(Store::new(tmp.path())), push: PushConfig::disabled() };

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
        let state = AppState { store: Arc::new(Store::new(tmp.path())), push: PushConfig::disabled() };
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
        let state = AppState { store: Arc::new(Store::new(tmp.path())), push: PushConfig::disabled() };

        let (s, j) = get(router(state), "/api/repos/alice/ghost").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert_eq!(j["error"], "repo_not_found");
        assert!(j["message"].as_str().is_some_and(|m| !m.is_empty()));
    }

    #[tokio::test]
    async fn commit_detail_endpoint() {
        let tmp = tempfile::TempDir::new().unwrap();
        seed_with_commit(tmp.path(), "alice", "beta");
        let state =
            AppState { store: Arc::new(Store::new(tmp.path())), push: PushConfig::disabled() };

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
}
