use crate::access::Access;
use crate::db::{rebind, Db};
use crate::error::DbError;
use crate::repo::Repo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collaborator {
    pub user_id: i64,
    pub username: String,
    pub role: Access,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Db {
    /// Grant `role`, or change an existing grant. The composite primary key
    /// makes add and change-role the same statement, so they cannot race into
    /// two rows.
    pub async fn upsert_collaborator(
        &self,
        repo: &Repo,
        user_id: i64,
        role: Access,
    ) -> Result<(), DbError> {
        // The owner is never a row here: that is what makes the owner
        // structurally unremovable and undemotable.
        if user_id == repo.owner_id {
            return Err(DbError::OwnerIsCollaborator);
        }
        // Owner is derived from repos.owner_id; a row granting it would be a
        // level the roster was never meant to hand out.
        if role == Access::Owner {
            return Err(DbError::InvalidRole);
        }
        let Some(role) = role.as_role_str() else {
            return Err(DbError::InvalidRole);
        };
        sqlx::query(&rebind(
            "INSERT INTO collaborators (repo_id, user_id, role, created_at) \
             VALUES (?, ?, ?, ?) \
             ON CONFLICT (repo_id, user_id) DO UPDATE SET role = ?",
            self.kind,
        ))
        .bind(repo.id)
        .bind(user_id)
        .bind(role)
        .bind(now())
        .bind(role)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn remove_collaborator(&self, repo_id: i64, user_id: i64) -> Result<(), DbError> {
        sqlx::query(&rebind(
            "DELETE FROM collaborators WHERE repo_id = ? AND user_id = ?",
            self.kind,
        ))
        .bind(repo_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_collaborators(&self, repo_id: i64) -> Result<Vec<Collaborator>, DbError> {
        let rows = sqlx::query_as::<_, (i64, String, String)>(&rebind(
            "SELECT u.id, u.username, c.role FROM collaborators c \
             JOIN users u ON u.id = c.user_id \
             WHERE c.repo_id = ? ORDER BY u.username",
            self.kind,
        ))
        .bind(repo_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(user_id, username, role)| {
                Access::from_role_str(&role).map(|role| Collaborator {
                    user_id,
                    username,
                    role,
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::access::Access;
    use crate::db::tests::mem_db;
    use crate::error::DbError;

    #[tokio::test]
    async fn upsert_lists_and_changes_role_in_place() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();

        db.upsert_collaborator(&repo, bob.id, Access::Read)
            .await
            .unwrap();
        let rows = db.list_collaborators(repo.id).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].username, "bob");
        assert_eq!(rows[0].role, Access::Read);

        // Re-granting updates the single row rather than inserting a second.
        db.upsert_collaborator(&repo, bob.id, Access::Write)
            .await
            .unwrap();
        let rows = db.list_collaborators(repo.id).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].role, Access::Write);
    }

    #[tokio::test]
    async fn owner_cannot_be_a_collaborator() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        assert!(matches!(
            db.upsert_collaborator(&repo, alice.id, Access::Admin).await,
            Err(DbError::OwnerIsCollaborator)
        ));
    }

    #[tokio::test]
    async fn access_none_is_not_a_grantable_role() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        assert!(matches!(
            db.upsert_collaborator(&repo, bob.id, Access::None).await,
            Err(DbError::InvalidRole)
        ));
    }

    #[tokio::test]
    async fn owner_is_not_a_grantable_role() {
        // Owner is derived from repos.owner_id. A row granting it would be a
        // level the roster was never meant to hand out.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();
        assert!(matches!(
            db.upsert_collaborator(&repo, bob.id, Access::Owner).await,
            Err(DbError::InvalidRole)
        ));
        assert!(db.list_collaborators(repo.id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn remove_is_idempotent() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Read)
            .await
            .unwrap();
        db.remove_collaborator(repo.id, bob.id).await.unwrap();
        db.remove_collaborator(repo.id, bob.id).await.unwrap();
        assert!(db.list_collaborators(repo.id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn corrupt_role_grants_nothing() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        sqlx::query("INSERT INTO collaborators (repo_id, user_id, role, created_at) VALUES (?, ?, 'superuser', 0)")
            .bind(repo.id)
            .bind(bob.id)
            .execute(&db.pool)
            .await
            .unwrap();
        assert!(db.list_collaborators(repo.id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn deleting_a_repo_cascades_its_collaborators() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Read)
            .await
            .unwrap();
        db.delete_repo(repo.id).await.unwrap();
        // A dangling row would silently grant access to a recreated repo id.
        let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM collaborators")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
