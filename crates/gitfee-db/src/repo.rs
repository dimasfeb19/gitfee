use crate::db::Db;
use crate::error::DbError;
use crate::user::valid_username;

#[derive(Debug, Clone)]
pub struct Repo {
    pub id: i64,
    pub owner_id: i64,
    pub owner: String,
    pub name: String,
    pub visibility: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoRef {
    pub owner: String,
    pub name: String,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Db {
    pub async fn create_repo(
        &self,
        owner_id: i64,
        name: &str,
        visibility: &str,
    ) -> Result<Repo, DbError> {
        if !valid_username(name) {
            return Err(DbError::InvalidName);
        }
        let vis = if visibility == "private" {
            "private"
        } else {
            "public"
        };
        let res = sqlx::query(
            "INSERT INTO repos (owner_id, name, visibility, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(owner_id)
        .bind(name)
        .bind(vis)
        .bind(now())
        .execute(&self.pool)
        .await;
        if let Err(sqlx::Error::Database(e)) = &res
            && e.is_unique_violation()
        {
            return Err(DbError::Conflict);
        }
        res?;
        let owner = sqlx::query_as::<_, (String,)>("SELECT username FROM users WHERE id = ?")
            .bind(owner_id)
            .fetch_one(&self.pool)
            .await?
            .0;
        self.find_repo(&owner, name).await?.ok_or(DbError::Conflict)
    }

    pub async fn list_repos(&self) -> Result<Vec<RepoRef>, DbError> {
        let rows = sqlx::query_as::<_, (String, String)>(
            "SELECT u.username, r.name FROM repos r JOIN users u ON u.id = r.owner_id \
             ORDER BY u.username, r.name",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(owner, name)| RepoRef { owner, name })
            .collect())
    }

    pub async fn find_repo(&self, owner: &str, name: &str) -> Result<Option<Repo>, DbError> {
        let row = sqlx::query_as::<_, (i64, i64, String, String, String)>(
            "SELECT r.id, r.owner_id, u.username, r.name, r.visibility \
             FROM repos r JOIN users u ON u.id = r.owner_id \
             WHERE u.username = ? AND r.name = ?",
        )
        .bind(owner)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id, owner_id, owner, name, visibility)| Repo {
            id,
            owner_id,
            owner,
            name,
            visibility,
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::mem_db;

    #[tokio::test]
    async fn create_find_and_list_repos() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let r = db.create_repo(alice.id, "hello", "public").await.unwrap();
        assert_eq!(r.owner, "alice");
        assert_eq!(r.name, "hello");
        let found = db.find_repo("alice", "hello").await.unwrap().unwrap();
        assert_eq!(found.owner_id, alice.id);
        assert!(db.find_repo("alice", "ghost").await.unwrap().is_none());
        let list = db.list_repos().await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].owner, "alice");
    }

    #[tokio::test]
    async fn duplicate_repo_per_owner_conflicts() {
        let db = mem_db().await;
        let a = db.create_user("alice", "a@e.co", "p").await.unwrap();
        db.create_repo(a.id, "hello", "public").await.unwrap();
        assert!(matches!(
            db.create_repo(a.id, "hello", "public").await,
            Err(crate::DbError::Conflict)
        ));
    }

    #[tokio::test]
    async fn rejects_bad_repo_name() {
        let db = mem_db().await;
        let a = db.create_user("alice", "a@e.co", "p").await.unwrap();
        assert!(matches!(
            db.create_repo(a.id, "bad/name", "public").await,
            Err(crate::DbError::InvalidName)
        ));
    }
}
