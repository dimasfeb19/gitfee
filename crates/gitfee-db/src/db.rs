use crate::error::DbError;
use sqlx::AnyPool;
use sqlx::any::AnyPoolOptions;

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

/// Rewrites `?` placeholders to `$1, $2, ...` for postgres. sqlx's `Any`
/// driver does not do this rewrite itself, so every parameterized query
/// must be passed through this before use. sqlite is left unchanged since
/// it accepts `?` natively. Assumes no `?` appears inside string literals
/// in our SQL, which holds for all queries in this crate.
pub(crate) fn rebind(sql: &str, kind: Backend) -> String {
    if kind == Backend::Sqlite {
        return sql.to_string();
    }
    let mut out = String::with_capacity(sql.len() + 8);
    let mut n = 0u32;
    for ch in sql.chars() {
        if ch == '?' {
            n += 1;
            out.push('$');
            out.push_str(&n.to_string());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Seconds since the epoch. Every table's `created_at` uses this.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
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
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    // SQLite ignores REFERENCES unless this is set per connection,
                    // which would leave `collaborators` ON DELETE CASCADE inert.
                    if kind == Backend::Sqlite {
                        sqlx::query("PRAGMA foreign_keys = ON")
                            .execute(&mut *conn)
                            .await?;
                    }
                    Ok(())
                })
            })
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
            format!(
                "CREATE TABLE IF NOT EXISTS tokens (\
                 id {id_pk}, user_id {int} NOT NULL REFERENCES users(id), \
                 name TEXT NOT NULL, token_hash TEXT NOT NULL UNIQUE, \
                 created_at {int} NOT NULL)"
            ),
            format!(
                "CREATE TABLE IF NOT EXISTS user_keys (\
                 id {id_pk}, user_id {int} NOT NULL REFERENCES users(id), \
                 name TEXT NOT NULL, algo TEXT NOT NULL, key_blob TEXT NOT NULL, \
                 fingerprint TEXT NOT NULL UNIQUE, created_at {int} NOT NULL)"
            ),
            format!(
                "CREATE TABLE IF NOT EXISTS collaborators (\
                 repo_id {int} NOT NULL REFERENCES repos(id) ON DELETE CASCADE, \
                 user_id {int} NOT NULL REFERENCES users(id), \
                 role TEXT NOT NULL, created_at {int} NOT NULL, \
                 PRIMARY KEY (repo_id, user_id))"
            ),
            format!(
                "CREATE TABLE IF NOT EXISTS repo_transfers (\
                 repo_id {int} PRIMARY KEY REFERENCES repos(id) ON DELETE CASCADE, \
                 to_user_id {int} NOT NULL REFERENCES users(id), \
                 created_at {int} NOT NULL)"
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
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A fresh database for one test. On sqlite that is an in-memory db, which
    /// is private to its connection for free. On postgres it is a private
    /// SCHEMA: the tests run in parallel, and they would otherwise collide on
    /// the first `alice` each of them creates.
    pub(crate) async fn mem_db() -> Db {
        let Ok(base) = std::env::var("GITFEE_TEST_DATABASE_URL") else {
            return Db::connect("sqlite::memory:").await.unwrap();
        };

        // Nanos alone collide - parallel tests land on the same tick.
        static N: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let schema = format!("t_{nanos}_{}", N.fetch_add(1, Ordering::Relaxed));

        sqlx::any::install_default_drivers();
        let admin = AnyPoolOptions::new()
            .max_connections(1)
            .connect(&base)
            .await
            .unwrap();
        sqlx::query(&format!("CREATE SCHEMA {schema}"))
            .execute(&admin)
            .await
            .unwrap();
        admin.close().await;

        // search_path sends Db::connect's CREATE TABLEs into our schema, so the
        // test gets its own copy of every table without touching production code.
        let sep = if base.contains('?') { '&' } else { '?' };
        let url = format!("{base}{sep}options=-c%20search_path%3D{schema}");
        Db::connect(&url).await.unwrap()
    }

    #[tokio::test]
    async fn connect_creates_tables() {
        let db = mem_db().await;
        // Querying each table with a trivial predicate succeeds once it exists.
        for table in ["users", "repos", "sessions", "tokens", "user_keys", "collaborators"] {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            let (count,): (i64,) = sqlx::query_as(&sql).fetch_one(&db.pool).await.unwrap();
            assert_eq!(count, 0);
        }
    }
}
