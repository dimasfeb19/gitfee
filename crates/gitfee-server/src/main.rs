mod access;
mod auth;
mod collab;
mod error;
mod git_http;
mod handlers;
mod storage_migration;

use gitfee_db::{Db, build_session_store};
use gitfee_git::Store;
use handlers::{AppState, router};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let repos_root = std::env::var("GITFEE_REPOS_ROOT").unwrap_or_else(|_| "./data/repos".into());
    let addr = std::env::var("GITFEE_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());

    let db_url = std::env::var("GITFEE_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://./data/gitfee.db?mode=rwc".into());
    let db = Arc::new(Db::connect(&db_url).await.expect("connect gitfee database"));

    let backend = std::env::var("GITFEE_SESSION_BACKEND").unwrap_or_else(|_| "sql".into());
    let redis_url =
        std::env::var("GITFEE_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6399".into());
    let sessions = build_session_store(&backend, &db, &redis_url)
        .await
        .expect("build session store");
    let session_ttl = std::env::var("GITFEE_SESSION_TTL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(604800);

    let push = git_http::PushConfig {
        create: std::env::var("GITFEE_PUSH_CREATE")
            .map(|v| git_http::parse_bool(&v))
            .unwrap_or(false),
    };
    let store = Arc::new(Store::new(&repos_root));
    if let Err(e) =
        storage_migration::migrate_to_id_layout(std::path::Path::new(&repos_root), &db, &store)
            .await
    {
        panic!("gitfee: repo storage migration failed: {e}");
    }
    let state = AppState {
        store: store.clone(),
        push,
        db,
        sessions,
        session_ttl,
    };
    let ssh_addr = std::env::var("GITFEE_SSH_ADDR").unwrap_or_else(|_| "127.0.0.1:4487".into());
    let ssh_host_key = std::env::var("GITFEE_SSH_HOST_KEY_PATH")
        .unwrap_or_else(|_| "data/ssh/host_ed25519".into());
    {
        let ssh_ctx = gitfee_ssh::SshContext {
            db: state.db.clone(),
            store: state.store.clone(),
        };
        let ssh_config = gitfee_ssh::SshConfig {
            addr: ssh_addr.clone(),
            host_key_path: ssh_host_key.into(),
            push_create: state.push.create,
        };
        tokio::spawn(async move {
            if let Err(e) = gitfee_ssh::serve(ssh_config, ssh_ctx).await {
                eprintln!("gitfee: ssh server error: {e}");
            }
        });
        println!("gitfee-ssh listening on {ssh_addr}");
    }

    let app = router(state);

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("gitfee-server listening on http://{addr}");
    axum::serve(listener, app).await.unwrap();
}
