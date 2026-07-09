use crate::db::{Db, rebind};
use crate::error::DbError;
use crate::session::{gen_token, hash_token};

#[derive(Debug, Clone)]
pub struct TokenInfo {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Db {
    pub async fn create_token(
        &self,
        user_id: i64,
        name: &str,
    ) -> Result<(String, TokenInfo), DbError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidName);
        }
        let raw = format!("gitfee_pat_{}", gen_token());
        let hash = hash_token(&raw);
        let created = now();
        sqlx::query(&rebind(
            "INSERT INTO tokens (user_id, name, token_hash, created_at) VALUES (?, ?, ?, ?)",
            self.kind,
        ))
        .bind(user_id)
        .bind(name)
        .bind(&hash)
        .bind(created)
        .execute(&self.pool)
        .await?;
        let id = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT id FROM tokens WHERE token_hash = ?",
            self.kind,
        ))
        .bind(&hash)
        .fetch_one(&self.pool)
        .await?
        .0;
        Ok((
            raw,
            TokenInfo {
                id,
                name: name.to_string(),
                created_at: created,
            },
        ))
    }

    pub async fn verify_token(&self, raw: &str) -> Result<Option<i64>, DbError> {
        let hash = hash_token(raw);
        let row = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT user_id FROM tokens WHERE token_hash = ?",
            self.kind,
        ))
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(uid,)| uid))
    }

    pub async fn list_tokens(&self, user_id: i64) -> Result<Vec<TokenInfo>, DbError> {
        let rows = sqlx::query_as::<_, (i64, String, i64)>(&rebind(
            "SELECT id, name, created_at FROM tokens WHERE user_id = ? ORDER BY created_at DESC, id DESC",
            self.kind,
        ))
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, name, created_at)| TokenInfo {
                id,
                name,
                created_at,
            })
            .collect())
    }

    pub async fn delete_token(&self, user_id: i64, token_id: i64) -> Result<(), DbError> {
        sqlx::query(&rebind(
            "DELETE FROM tokens WHERE id = ? AND user_id = ?",
            self.kind,
        ))
        .bind(token_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::mem_db;

    #[tokio::test]
    async fn create_verify_list_delete_tokens() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let (raw, info) = db.create_token(alice.id, "laptop").await.unwrap();
        assert!(raw.starts_with("gitfee_pat_"), "raw: {raw}");
        assert_eq!(info.name, "laptop");
        // raw resolves to the owning user; garbage does not
        assert_eq!(db.verify_token(&raw).await.unwrap(), Some(alice.id));
        assert_eq!(db.verify_token("gitfee_pat_nope").await.unwrap(), None);
        // listing shows the token, never a hash/raw
        let list = db.list_tokens(alice.id).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "laptop");
        // delete revokes it
        db.delete_token(alice.id, info.id).await.unwrap();
        assert_eq!(db.verify_token(&raw).await.unwrap(), None);
        assert!(db.list_tokens(alice.id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn delete_is_scoped_to_the_owner() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let (raw, info) = db.create_token(alice.id, "k").await.unwrap();
        // bob cannot delete alice's token: no-op, still valid
        db.delete_token(bob.id, info.id).await.unwrap();
        assert_eq!(db.verify_token(&raw).await.unwrap(), Some(alice.id));
    }

    #[tokio::test]
    async fn rejects_blank_name() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        assert!(matches!(
            db.create_token(alice.id, "   ").await,
            Err(crate::DbError::InvalidName)
        ));
    }
}
