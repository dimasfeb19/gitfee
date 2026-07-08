use crate::error::DbError;
use sqlx::any::AnyPoolOptions;
use sqlx::AnyPool;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Sqlite,
    Postgres,
}

#[derive(Clone)]
pub struct Db {
    pub(crate) pool: AnyPool,
    pub(crate) kind: Backend,
}

impl Db {
    /// Connect from a url (e.g. `sqlite://./data/gitfee.db`, `sqlite::memory:`,
    /// `postgres://...`) and apply the schema.
    pub async fn connect(url: &str) -> Result<Db, DbError> {
        sqlx::any::install_default_drivers();
        let kind = if url.starts_with("postgres") {
            Backend::Postgres
        } else if url.starts_with("sqlite") {
            Backend::Sqlite
        } else {
            return Err(DbError::UnsupportedUrl);
        };
        // sqlite in-memory urls are per-connection databases, so a pool with more
        // than one connection would see an empty db on every other checkout.
        let max_conns = match kind {
            Backend::Sqlite if url.contains(":memory:") => 1,
            _ => 5,
        };
        let pool = AnyPoolOptions::new()
            .max_connections(max_conns)
            .connect(url)
            .await?;
        let db = Db { pool, kind };
        db.migrate().await?;
        Ok(db)
    }

    async fn migrate(&self) -> Result<(), DbError> {
        let id_pk = match self.kind {
            Backend::Sqlite => "INTEGER PRIMARY KEY AUTOINCREMENT",
            Backend::Postgres => "BIGSERIAL PRIMARY KEY",
        };
        let int = "BIGINT";
        let stmts = [
            format!(
                "CREATE TABLE IF NOT EXISTS users (\
                 id {id_pk}, username TEXT UNIQUE NOT NULL, email TEXT NOT NULL, \
                 password_hash TEXT NOT NULL, created_at {int} NOT NULL)"
            ),
            format!(
                "CREATE TABLE IF NOT EXISTS repos (\
                 id {id_pk}, owner_id {int} NOT NULL REFERENCES users(id), \
                 name TEXT NOT NULL, visibility TEXT NOT NULL DEFAULT 'public', \
                 created_at {int} NOT NULL, UNIQUE(owner_id, name))"
            ),
            format!(
                "CREATE TABLE IF NOT EXISTS sessions (\
                 token_hash TEXT PRIMARY KEY, user_id {int} NOT NULL, \
                 expires_at {int} NOT NULL, created_at {int} NOT NULL)"
            ),
        ];
        for s in stmts {
            sqlx::query(&s).execute(&self.pool).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) async fn mem_db() -> Db {
        Db::connect("sqlite::memory:").await.unwrap()
    }

    #[tokio::test]
    async fn connect_creates_tables() {
        let db = mem_db().await;
        // Querying each table with a trivial predicate succeeds once it exists.
        for table in ["users", "repos", "sessions"] {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            let (count,): (i64,) = sqlx::query_as(&sql).fetch_one(&db.pool).await.unwrap();
            assert_eq!(count, 0);
        }
    }
}
