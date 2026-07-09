use crate::db::{Db, rebind};
use crate::error::DbError;
use ssh_key::{HashAlg, PublicKey};

#[derive(Debug, Clone)]
pub struct KeyInfo {
    pub id: i64,
    pub name: String,
    pub algo: String,
    pub fingerprint: String,
    pub created_at: i64,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Db {
    pub async fn add_key(
        &self,
        user_id: i64,
        name: &str,
        public_key_text: &str,
    ) -> Result<KeyInfo, DbError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidName);
        }
        let key = PublicKey::from_openssh(public_key_text).map_err(|_| DbError::InvalidKey)?;
        let algo = key.algorithm().as_str().to_string();
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        let key_blob = key.to_openssh().map_err(|_| DbError::InvalidKey)?;
        let created = now();
        let res = sqlx::query(&rebind(
            "INSERT INTO user_keys (user_id, name, algo, key_blob, fingerprint, created_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
            self.kind,
        ))
        .bind(user_id)
        .bind(name)
        .bind(&algo)
        .bind(&key_blob)
        .bind(&fingerprint)
        .bind(created)
        .execute(&self.pool)
        .await;
        if let Err(sqlx::Error::Database(e)) = &res
            && e.is_unique_violation()
        {
            return Err(DbError::Conflict);
        }
        res?;
        let id = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT id FROM user_keys WHERE fingerprint = ?",
            self.kind,
        ))
        .bind(&fingerprint)
        .fetch_one(&self.pool)
        .await?
        .0;
        Ok(KeyInfo {
            id,
            name: name.to_string(),
            algo,
            fingerprint,
            created_at: created,
        })
    }

    pub async fn find_user_by_key_fingerprint(&self, fp: &str) -> Result<Option<i64>, DbError> {
        let row = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT user_id FROM user_keys WHERE fingerprint = ?",
            self.kind,
        ))
        .bind(fp)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(uid,)| uid))
    }

    pub async fn list_keys(&self, user_id: i64) -> Result<Vec<KeyInfo>, DbError> {
        let rows = sqlx::query_as::<_, (i64, String, String, String, i64)>(&rebind(
            "SELECT id, name, algo, fingerprint, created_at FROM user_keys \
             WHERE user_id = ? ORDER BY created_at DESC, id DESC",
            self.kind,
        ))
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, name, algo, fingerprint, created_at)| KeyInfo {
                id,
                name,
                algo,
                fingerprint,
                created_at,
            })
            .collect())
    }

    pub async fn delete_key(&self, user_id: i64, key_id: i64) -> Result<(), DbError> {
        sqlx::query(&rebind(
            "DELETE FROM user_keys WHERE id = ? AND user_id = ?",
            self.kind,
        ))
        .bind(key_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::mem_db;

    // a real, throwaway ed25519 public key generated for these tests only
    const KEY_A: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDoaHbSFgPPfbi5+1Tz27xxJ0H+m5ol8jhfZzycdO47Z test-a";

    #[tokio::test]
    async fn add_find_list_delete_keys() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let info = db.add_key(alice.id, "laptop", KEY_A).await.unwrap();
        assert_eq!(info.name, "laptop");
        // pins the exact fingerprint ssh-keygen computes for KEY_A, so any
        // divergence between our ssh-key version and russh's shows up here
        // instead of only in an e2e test that depends on both being present.
        assert_eq!(
            info.fingerprint,
            "SHA256:MvP85bltvuKVcHQZOZwOe8XDZF5aKHfZY2AuprV4EfI"
        );
        assert_eq!(info.algo, "ssh-ed25519");
        assert_eq!(
            db.find_user_by_key_fingerprint(&info.fingerprint)
                .await
                .unwrap(),
            Some(alice.id)
        );
        assert_eq!(
            db.find_user_by_key_fingerprint("SHA256:nope")
                .await
                .unwrap(),
            None
        );
        let list = db.list_keys(alice.id).await.unwrap();
        assert_eq!(list.len(), 1);
        db.delete_key(alice.id, info.id).await.unwrap();
        assert_eq!(
            db.find_user_by_key_fingerprint(&info.fingerprint)
                .await
                .unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn delete_is_owner_scoped() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let info = db.add_key(alice.id, "k", KEY_A).await.unwrap();
        db.delete_key(bob.id, info.id).await.unwrap(); // no-op
        assert_eq!(
            db.find_user_by_key_fingerprint(&info.fingerprint)
                .await
                .unwrap(),
            Some(alice.id)
        );
    }

    #[tokio::test]
    async fn rejects_malformed_key_and_blank_name() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        assert!(matches!(
            db.add_key(alice.id, "k", "not a key").await,
            Err(crate::DbError::InvalidKey)
        ));
        assert!(matches!(
            db.add_key(alice.id, "  ", KEY_A).await,
            Err(crate::DbError::InvalidName)
        ));
    }
}
