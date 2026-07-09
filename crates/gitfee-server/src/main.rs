mod auth;
mod error;
mod git_http;
mod handlers;

use gitfee_db::{build_session_store, Db};
use gitfee_git::Store;
use handlers::{AppState, WebCommitConfig, router};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let repos_root = std::env::var("GITFEE_REPOS_ROOT").unwrap_or_else(|_| "./data/repos".into());
    let addr = std::env::var("GITFEE_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());

    let db_url = std::env::var("GITFEE_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://./data/gitfee.db?mode=rwc".into());
    let db = Arc::new(Db::connect(&db_url).await.expect("connect gitfee database"));

    let backend = std::env::var("GITFEE_SESSION_BACKEND").unwrap_or_else(|_| "sql".into());
    let redis_url = std::env::var("GITFEE_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6399".into());
    let sessions = build_session_store(&backend, &db, &redis_url)
        .await
        .expect("build session store");
    let session_ttl = std::env::var("GITFEE_SESSION_TTL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(604800);

    let push = git_http::PushConfig {
        user: std::env::var("GITFEE_PUSH_USER").unwrap_or_else(|_| "git".into()),
        token: std::env::var("GITFEE_PUSH_TOKEN").unwrap_or_default(),
        create: std::env::var("GITFEE_PUSH_CREATE")
            .map(|v| git_http::parse_bool(&v))
            .unwrap_or(false),
    };
    let web_commit = WebCommitConfig {
        name: std::env::var("GITFEE_WEB_AUTHOR_NAME").unwrap_or_else(|_| "gitfee-web".into()),
        email: std::env::var("GITFEE_WEB_AUTHOR_EMAIL").unwrap_or_else(|_| "web@gitfee.local".into()),
    };
    let state = AppState {
        store: Arc::new(Store::new(repos_root)),
        push,
        web_commit,
        db,
        sessions,
        session_ttl,
    };
    let app = router(state);

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("gitfee-server listening on http://{addr}");
    axum::serve(listener, app).await.unwrap();
}
