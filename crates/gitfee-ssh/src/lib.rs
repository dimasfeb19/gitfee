mod handler;
mod host_key;

use gitfee_db::Db;
use gitfee_git::Store;
use handler::{Backend, SshSession};
use russh::server::{Config, Server};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub struct SshConfig {
    pub addr: String,
    pub host_key_path: PathBuf,
    pub push_create: bool,
}

pub struct SshContext {
    pub db: Arc<Db>,
    pub store: Arc<Store>,
}

struct GitfeeServer {
    backend: Backend,
}

impl Server for GitfeeServer {
    type Handler = SshSession;

    fn new_client(&mut self, _addr: Option<std::net::SocketAddr>) -> SshSession {
        SshSession::new(self.backend.clone())
    }
}

pub async fn serve(config: SshConfig, ctx: SshContext) -> std::io::Result<()> {
    let host_key = host_key::load_or_generate(&config.host_key_path)?;
    let ssh_config = Arc::new(Config {
        keys: vec![host_key],
        auth_rejection_time: Duration::from_secs(1),
        ..Default::default()
    });
    let backend = Backend {
        db: ctx.db,
        store: ctx.store,
        push_create: config.push_create,
    };
    let mut server = GitfeeServer { backend };
    server
        .run_on_address(ssh_config, config.addr.as_str())
        .await
}
