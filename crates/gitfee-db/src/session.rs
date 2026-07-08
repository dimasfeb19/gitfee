use crate::db::{rebind, Backend, Db};
use crate::error::DbError;
use async_trait::async_trait;
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::AnyPool;
use std::sync::Arc;

/// A 256-bit random token as hex. The raw value is returned once (goes into
/// a cookie); only its hash is stored.
pub fn gen_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn hash_token(raw: &str) -> String {
    let mut h = Sha256::new();
    h.update(raw.as_bytes());
    hex::encode(h.finalize())
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn create(&self, user_id: i64, ttl_secs: i64) -> Result<String, DbError>;
    async fn user_id(&self, raw_token: &str) -> Result<Option<i64>, DbError>;
    async fn revoke(&self, raw_token: &str) -> Result<(), DbError>;
}

pub struct SqlSessions {
    pool: AnyPool,
    kind: Backend,
}

impl SqlSessions {
    pub fn new(db: &Db) -> SqlSessions {
        SqlSessions {
            pool: db.pool.clone(),
            kind: db.kind,
        }
    }
}

#[async_trait]
impl SessionStore for SqlSessions {
    async fn create(&self, user_id: i64, ttl_secs: i64) -> Result<String, DbError> {
        let raw = gen_token();
        let hash = hash_token(&raw);
        let created = now();
        sqlx::query(&rebind(
            "INSERT INTO sessions (token_hash, user_id, expires_at, created_at) VALUES (?, ?, ?, ?)",
            self.kind,
        ))
        .bind(&hash)
        .bind(user_id)
        .bind(created + ttl_secs)
        .bind(created)
        .execute(&self.pool)
        .await?;
        Ok(raw)
    }

    async fn user_id(&self, raw_token: &str) -> Result<Option<i64>, DbError> {
        let hash = hash_token(raw_token);
        let row = sqlx::query_as::<_, (i64, i64)>(&rebind(
            "SELECT user_id, expires_at FROM sessions WHERE token_hash = ?",
            self.kind,
        ))
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some((uid, exp)) if exp > now() => Ok(Some(uid)),
            Some(_) => {
                // expired: best-effort cleanup, then miss
                let _ = sqlx::query(&rebind("DELETE FROM sessions WHERE token_hash = ?", self.kind))
                    .bind(&hash)
                    .execute(&self.pool)
                    .await;
                Ok(None)
            }
            None => Ok(None),
        }
    }

    async fn revoke(&self, raw_token: &str) -> Result<(), DbError> {
        let hash = hash_token(raw_token);
        sqlx::query(&rebind("DELETE FROM sessions WHERE token_hash = ?", self.kind))
            .bind(&hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

/// Picks the session backend from config. "redis" uses RedisSessions,
/// anything else falls back to the SQL-backed store.
pub async fn build_session_store(
    backend: &str,
    db: &Db,
    redis_url: &str,
) -> Result<Arc<dyn SessionStore>, DbError> {
    if backend == "redis" {
        let r = crate::redis_session::RedisSessions::connect(redis_url).await?;
        Ok(Arc::new(r))
    } else {
        Ok(Arc::new(SqlSessions::new(db)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::mem_db;

    #[tokio::test]
    async fn create_resolve_and_revoke() {
        let db = mem_db().await;
        let store = SqlSessions::new(&db);
        let token = store.create(42, 3600).await.unwrap();
        assert_eq!(store.user_id(&token).await.unwrap(), Some(42));
        store.revoke(&token).await.unwrap();
        assert_eq!(store.user_id(&token).await.unwrap(), None);
        assert_eq!(store.user_id("not-a-token").await.unwrap(), None);
    }

    #[tokio::test]
    async fn expired_session_does_not_resolve() {
        let db = mem_db().await;
        let store = SqlSessions::new(&db);
        let token = store.create(7, -1).await.unwrap(); // already expired
        assert_eq!(store.user_id(&token).await.unwrap(), None);
    }
}
