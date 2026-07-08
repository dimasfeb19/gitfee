mod error;
mod git_http;
mod handlers;

use gitfee_git::Store;
use handlers::{AppState, router};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let repos_root = std::env::var("GITFEE_REPOS_ROOT").unwrap_or_else(|_| "./data/repos".into());
    let addr = std::env::var("GITFEE_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());

    let push = git_http::PushConfig {
        user: std::env::var("GITFEE_PUSH_USER").unwrap_or_else(|_| "git".into()),
        token: std::env::var("GITFEE_PUSH_TOKEN").unwrap_or_default(),
        create: std::env::var("GITFEE_PUSH_CREATE")
            .map(|v| git_http::parse_bool(&v))
            .unwrap_or(true),
    };
    let state = AppState { store: Arc::new(Store::new(repos_root)), push };
    let app = router(state);

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("gitfee-server listening on http://{addr}");
    axum::serve(listener, app).await.unwrap();
}
