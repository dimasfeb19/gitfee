use crate::error::DbError;
use crate::session::{gen_token, hash_token, SessionStore};
use async_trait::async_trait;
use redis::AsyncCommands;

pub struct RedisSessions {
    client: redis::Client,
}

impl RedisSessions {
    pub async fn connect(url: &str) -> Result<RedisSessions, DbError> {
        let client = redis::Client::open(url)?;
        // Fail fast if unreachable.
        let mut conn = client.get_multiplexed_async_connection().await?;
        let _: String = redis::cmd("PING").query_async(&mut conn).await?;
        Ok(RedisSessions { client })
    }

    fn key(hash: &str) -> String {
        format!("gitfee:session:{hash}")
    }
}

#[async_trait]
impl SessionStore for RedisSessions {
    async fn create(&self, user_id: i64, ttl_secs: i64) -> Result<String, DbError> {
        let raw = gen_token();
        let key = Self::key(&hash_token(&raw));
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        let ttl = ttl_secs.max(1) as u64;
        let _: () = conn.set_ex(&key, user_id, ttl).await?;
        Ok(raw)
    }

    async fn user_id(&self, raw_token: &str) -> Result<Option<i64>, DbError> {
        let key = Self::key(&hash_token(raw_token));
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        let val: Option<i64> = conn.get(&key).await?;
        Ok(val)
    }

    async fn revoke(&self, raw_token: &str) -> Result<(), DbError> {
        let key = Self::key(&hash_token(raw_token));
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        let _: () = conn.del(&key).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionStore;

    // Runs only when a reachable redis url is provided, else skips.
    #[tokio::test]
    async fn redis_roundtrip_when_available() {
        let Ok(url) = std::env::var("GITFEE_TEST_REDIS_URL") else {
            eprintln!("skipping: set GITFEE_TEST_REDIS_URL to run");
            return;
        };
        let store = RedisSessions::connect(&url).await.unwrap();
        let token = store.create(99, 60).await.unwrap();
        assert_eq!(store.user_id(&token).await.unwrap(), Some(99));
        store.revoke(&token).await.unwrap();
        assert_eq!(store.user_id(&token).await.unwrap(), None);
    }
}
