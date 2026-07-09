use crate::access::{access_level, Access};
use crate::db::{rebind, Db};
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
        let name = name.to_ascii_lowercase();
        let vis = if visibility == "private" {
            "private"
        } else {
            "public"
        };
        let res = sqlx::query(&rebind(
            "INSERT INTO repos (owner_id, name, visibility, created_at) VALUES (?, ?, ?, ?)",
            self.kind,
        ))
        .bind(owner_id)
        .bind(&name)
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
        let owner = sqlx::query_as::<_, (String,)>(&rebind(
            "SELECT username FROM users WHERE id = ?",
            self.kind,
        ))
        .bind(owner_id)
        .fetch_one(&self.pool)
        .await?
        .0;
        self.find_repo(&owner, &name).await?.ok_or(DbError::Conflict)
    }

    pub async fn list_repos_visible_to(
        &self,
        viewer: Option<i64>,
    ) -> Result<Vec<RepoRef>, DbError> {
        let rows = sqlx::query_as::<_, (String, String)>(&rebind(
            "SELECT u.username, r.name FROM repos r JOIN users u ON u.id = r.owner_id \
             WHERE r.visibility = 'public' OR r.owner_id = ? \
                OR EXISTS (SELECT 1 FROM collaborators c WHERE c.repo_id = r.id AND c.user_id = ?) \
             ORDER BY u.username, r.name",
            self.kind,
        ))
        .bind(viewer.unwrap_or(-1))
        .bind(viewer.unwrap_or(-1))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(owner, name)| RepoRef { owner, name })
            .collect())
    }

    /// Resolve a repo together with the viewer's access to it. Returning the
    /// pair is the point: a caller cannot hold a repo and forget to compute
    /// its access level, because it never receives one without the other.
    ///
    /// `None` means the repo does not exist. `Some((repo, Access::None))`
    /// means it exists and the viewer may not see it.
    pub async fn find_repo_visible_to(
        &self,
        owner: &str,
        name: &str,
        viewer: Option<i64>,
    ) -> Result<Option<(Repo, Access)>, DbError> {
        let owner = owner.to_ascii_lowercase();
        let name = name.to_ascii_lowercase();
        let row = sqlx::query_as::<_, (i64, i64, String, String, String, Option<String>)>(&rebind(
            "SELECT r.id, r.owner_id, u.username, r.name, r.visibility, c.role \
             FROM repos r \
             JOIN users u ON u.id = r.owner_id \
             LEFT JOIN collaborators c ON c.repo_id = r.id AND c.user_id = ? \
             WHERE u.username = ? AND r.name = ?",
            self.kind,
        ))
        .bind(viewer.unwrap_or(-1))
        .bind(&owner)
        .bind(&name)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id, owner_id, owner, name, visibility, role)| {
            let repo = Repo { id, owner_id, owner, name, visibility };
            // An unparseable role resolves to no grant: fail closed.
            let collab = role.as_deref().and_then(Access::from_role_str);
            let access = access_level(&repo, viewer, collab);
            (repo, access)
        }))
    }

    pub(crate) async fn find_repo(&self, owner: &str, name: &str) -> Result<Option<Repo>, DbError> {
        let owner = owner.to_ascii_lowercase();
        let name = name.to_ascii_lowercase();
        let row = sqlx::query_as::<_, (i64, i64, String, String, String)>(&rebind(
            "SELECT r.id, r.owner_id, u.username, r.name, r.visibility \
             FROM repos r JOIN users u ON u.id = r.owner_id \
             WHERE u.username = ? AND r.name = ?",
            self.kind,
        ))
        .bind(&owner)
        .bind(&name)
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

    pub async fn delete_repo(&self, repo_id: i64) -> Result<(), DbError> {
        sqlx::query(&rebind("DELETE FROM repos WHERE id = ?", self.kind))
            .bind(repo_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::mem_db;
    use crate::session::SessionStore;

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
        let list = db.list_repos_visible_to(None).await.unwrap();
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

    #[tokio::test]
    async fn repo_names_are_case_insensitive() {
        let db = mem_db().await;
        let a = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let r = db.create_repo(a.id, "Hello", "public").await.unwrap();
        assert_eq!(r.name, "hello");
        assert!(matches!(db.create_repo(a.id, "HELLO", "public").await, Err(crate::DbError::Conflict)));
        assert!(db.find_repo("Alice", "hello").await.unwrap().is_some()); // lookup is case-insensitive too
    }

    #[tokio::test]
    async fn delete_repo_removes_row() {
        let db = mem_db().await;
        let a = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let r = db.create_repo(a.id, "gone", "public").await.unwrap();
        db.delete_repo(r.id).await.unwrap();
        assert!(db.find_repo("alice", "gone").await.unwrap().is_none());
    }

    // Proves the ? -> $N rebind (db::rebind) actually works against a real
    // postgres server, where sqlx's Any driver does not rewrite placeholders
    // itself. Runs only when GITFEE_TEST_DATABASE_URL is set, else skips.
    #[tokio::test]
    async fn listing_hides_other_peoples_private_repos() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        db.create_repo(alice.id, "open", "public").await.unwrap();
        db.create_repo(alice.id, "secret", "private").await.unwrap();

        let anon = db.list_repos_visible_to(None).await.unwrap();
        assert_eq!(anon.len(), 1);
        assert_eq!(anon[0].name, "open");

        let as_bob = db.list_repos_visible_to(Some(bob.id)).await.unwrap();
        assert_eq!(as_bob.len(), 1);
        assert_eq!(as_bob[0].name, "open");

        let as_alice = db.list_repos_visible_to(Some(alice.id)).await.unwrap();
        assert_eq!(as_alice.len(), 2);
    }

    #[tokio::test]
    async fn find_repo_visible_to_welds_access_to_the_repo() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "secret", "private").await.unwrap();

        // Absent and unreadable are different states, and the write paths need
        // to tell them apart to keep 403-vs-404 from becoming an oracle.
        assert!(db.find_repo_visible_to("alice", "ghost", Some(bob.id)).await.unwrap().is_none());
        let (_, access) = db.find_repo_visible_to("alice", "secret", Some(bob.id)).await.unwrap().unwrap();
        assert_eq!(access, crate::Access::None);

        db.upsert_collaborator(&repo, bob.id, crate::Access::Write).await.unwrap();
        let (r, access) = db.find_repo_visible_to("alice", "secret", Some(bob.id)).await.unwrap().unwrap();
        assert_eq!(access, crate::Access::Write);
        assert_eq!(r.name, "secret");

        let (_, access) = db.find_repo_visible_to("alice", "secret", Some(alice.id)).await.unwrap().unwrap();
        assert_eq!(access, crate::Access::Admin);
        let (_, access) = db.find_repo_visible_to("alice", "secret", None).await.unwrap().unwrap();
        assert_eq!(access, crate::Access::None);
    }

    #[tokio::test]
    async fn listing_includes_repos_you_collaborate_on() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "secret", "private").await.unwrap();

        assert!(db.list_repos_visible_to(Some(bob.id)).await.unwrap().is_empty());
        db.upsert_collaborator(&repo, bob.id, crate::Access::Read).await.unwrap();
        let seen = db.list_repos_visible_to(Some(bob.id)).await.unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].name, "secret");
        // A grant to bob must not make it visible to anyone else.
        assert!(db.list_repos_visible_to(None).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn postgres_roundtrip_when_available() {
        let Ok(url) = std::env::var("GITFEE_TEST_DATABASE_URL") else {
            eprintln!("skipping: set GITFEE_TEST_DATABASE_URL to run");
            return;
        };
        let db = crate::db::Db::connect(&url).await.unwrap();

        let suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let username = format!("pguser{suffix}");
        let reponame = format!("pgrepo{suffix}");

        let user = db
            .create_user(&username, "pg@e.co", "s3cret")
            .await
            .unwrap();
        assert_eq!(user.username, username);

        let repo = db
            .create_repo(user.id, &reponame, "public")
            .await
            .unwrap();
        assert_eq!(repo.owner, username);
        assert_eq!(repo.name, reponame);

        let found = db.find_repo(&username, &reponame).await.unwrap().unwrap();
        assert_eq!(found.id, repo.id);

        let store = crate::session::SqlSessions::new(&db);
        let token = store.create(user.id, 3600).await.unwrap();
        assert_eq!(store.user_id(&token).await.unwrap(), Some(user.id));
        store.revoke(&token).await.unwrap();
        assert_eq!(store.user_id(&token).await.unwrap(), None);
    }
}
