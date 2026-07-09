use gitfee_db::Db;
use gitfee_git::Store;
use russh::keys::ssh_key::{HashAlg, PublicKey};
use russh::server::{Auth, ChannelOpenHandle, Handler, Msg, Session};
use russh::{Channel, ChannelId};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct Backend {
    pub db: Arc<Db>,
    pub store: Arc<Store>,
    pub push_create: bool,
}

pub struct SshSession {
    backend: Backend,
    user_id: Option<i64>,
    channels: HashMap<ChannelId, Channel<Msg>>,
}

impl SshSession {
    pub fn new(backend: Backend) -> Self {
        SshSession {
            backend,
            user_id: None,
            channels: HashMap::new(),
        }
    }
}

impl Handler for SshSession {
    type Error = russh::Error;

    async fn auth_publickey(
        &mut self,
        _user: &str,
        public_key: &PublicKey,
    ) -> Result<Auth, Self::Error> {
        let fp = public_key.fingerprint(HashAlg::Sha256).to_string();
        match self.backend.db.find_user_by_key_fingerprint(&fp).await {
            Ok(Some(uid)) => {
                self.user_id = Some(uid);
                Ok(Auth::Accept)
            }
            _ => Ok(Auth::reject()),
        }
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel_id: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let Some(channel) = self.channels.remove(&channel_id) else {
            session.channel_failure(channel_id)?;
            return Ok(());
        };
        let Some(uid) = self.user_id else {
            session.channel_failure(channel_id)?;
            return Ok(());
        };
        let cmd = String::from_utf8_lossy(data).to_string();
        let backend = self.backend.clone();
        session.channel_success(channel_id)?;
        tokio::spawn(async move {
            crate::git_exec::run(channel, &cmd, backend, uid).await;
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The db computes fingerprints with ssh-key 0.6.x while russh 0.62
    // pulls ssh-key 0.7. SHA-256 fingerprints are spec-defined, so both must
    // produce the identical string for auth lookups to line up.
    #[test]
    fn sha256_fingerprint_matches_openssh() {
        let key = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDoaHbSFgPPfbi5+1Tz27xxJ0H+m5ol8jhfZzycdO47Z test-a",
        )
        .unwrap();
        assert_eq!(
            key.fingerprint(HashAlg::Sha256).to_string(),
            "SHA256:MvP85bltvuKVcHQZOZwOe8XDZF5aKHfZY2AuprV4EfI"
        );
    }
}
