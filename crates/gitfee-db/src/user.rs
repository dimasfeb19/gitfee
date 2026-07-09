use crate::db::{rebind, Db};
use crate::error::DbError;
use argon2::Argon2;
use argon2::password_hash::{
    PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng,
};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub email: String,
}

/// A username is a valid repo-owner segment: 1..=39 chars, ascii alphanumeric,
/// `-` or `_`, not starting/ending with a separator.
pub fn valid_username(s: &str) -> bool {
    let ok_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !s.is_empty()
        && s.len() <= 39
        && s.chars().all(ok_char)
        && !s.starts_with(['-', '_'])
        && !s.ends_with(['-', '_'])
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn hash_password(password: &str) -> Result<String, DbError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| DbError::Hash)
}

fn verify_password(password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

// A fixed hash to burn argon2 time against when there is no real user row,
// so a missing username costs the same as a wrong password (no timing leak
// of username existence). Computed once per process.
static DUMMY_HASH: OnceLock<String> = OnceLock::new();

fn dummy_hash() -> &'static str {
    DUMMY_HASH.get_or_init(|| {
        hash_password("gitfee-dummy-password-for-timing").expect("dummy hash must succeed")
    })
}

impl Db {
    pub async fn create_user(
        &self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<User, DbError> {
        if !valid_username(username) {
            return Err(DbError::InvalidName);
        }
        let username = username.to_ascii_lowercase();
        let hash = hash_password(password)?;
        let res = sqlx::query(&rebind(
            "INSERT INTO users (username, email, password_hash, created_at) VALUES (?, ?, ?, ?)",
            self.kind,
        ))
        .bind(&username)
        .bind(email)
        .bind(&hash)
        .bind(now())
        .execute(&self.pool)
        .await;
        if let Err(sqlx::Error::Database(e)) = &res
            && e.is_unique_violation()
        {
            return Err(DbError::Conflict);
        }
        res?;
        self.find_user_by_name(&username)
            .await?
            .ok_or(DbError::Conflict)
    }

    pub async fn verify_login(&self, username: &str, password: &str) -> Result<User, DbError> {
        let username = username.to_ascii_lowercase();
        let row = sqlx::query_as::<_, (i64, String, String, String)>(&rebind(
            "SELECT id, username, email, password_hash FROM users WHERE username = ?",
            self.kind,
        ))
        .bind(&username)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some((id, username, email, hash)) if verify_password(password, &hash) => Ok(User {
                id,
                username,
                email,
            }),
            _ => {
                // burn the same argon2 cost on a miss (unknown user or bad
                // password) so response timing does not leak user existence
                let _ = verify_password(password, dummy_hash());
                Err(DbError::BadCredentials)
            }
        }
    }

    pub async fn find_user(&self, id: i64) -> Result<Option<User>, DbError> {
        let row = sqlx::query_as::<_, (i64, String, String)>(&rebind(
            "SELECT id, username, email FROM users WHERE id = ?",
            self.kind,
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id, username, email)| User {
            id,
            username,
            email,
        }))
    }

    pub async fn find_user_by_name(&self, username: &str) -> Result<Option<User>, DbError> {
        let username = username.to_ascii_lowercase();
        let row = sqlx::query_as::<_, (i64, String, String)>(&rebind(
            "SELECT id, username, email FROM users WHERE username = ?",
            self.kind,
        ))
        .bind(&username)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id, username, email)| User {
            id,
            username,
            email,
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::mem_db;

    #[tokio::test]
    async fn create_then_verify_login() {
        let db = mem_db().await;
        let u = db.create_user("alice", "a@e.co", "s3cret").await.unwrap();
        assert_eq!(u.username, "alice");
        let back = db.verify_login("alice", "s3cret").await.unwrap();
        assert_eq!(back.id, u.id);
    }

    #[tokio::test]
    async fn wrong_password_is_rejected() {
        let db = mem_db().await;
        db.create_user("bob", "b@e.co", "right").await.unwrap();
        assert!(matches!(
            db.verify_login("bob", "wrong").await,
            Err(crate::DbError::BadCredentials)
        ));
        assert!(matches!(
            db.verify_login("nobody", "x").await,
            Err(crate::DbError::BadCredentials)
        ));
    }

    #[tokio::test]
    async fn duplicate_username_conflicts() {
        let db = mem_db().await;
        db.create_user("carol", "c@e.co", "p").await.unwrap();
        assert!(matches!(
            db.create_user("carol", "c2@e.co", "p").await,
            Err(crate::DbError::Conflict)
        ));
    }

    #[tokio::test]
    async fn usernames_are_case_insensitive() {
        let db = mem_db().await;
        let u = db.create_user("Bob", "b@e.co", "s3cret").await.unwrap();
        assert_eq!(u.username, "bob"); // stored canonical-lowercase
        // a case variant collides with the existing user
        assert!(matches!(db.create_user("BOB", "b2@e.co", "x").await, Err(crate::DbError::Conflict)));
        // login is case-insensitive on the username
        let back = db.verify_login("BOB", "s3cret").await.unwrap();
        assert_eq!(back.id, u.id);
    }

    #[tokio::test]
    async fn rejects_bad_username() {
        let db = mem_db().await;
        for bad in ["", "a/b", "..", "has space", "x".repeat(64).as_str()] {
            assert!(matches!(
                db.create_user(bad, "e@e.co", "p").await,
                Err(crate::DbError::InvalidName)
            ));
        }
    }
}
