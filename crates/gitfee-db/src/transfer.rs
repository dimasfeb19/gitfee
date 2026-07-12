use crate::db::{rebind, Db};
use crate::error::DbError;
use crate::repo::Repo;

/// An offer addressed to a user, as their inbox needs to render it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTransfer {
    pub repo_id: i64,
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
    /// Offer `repo` to `to_user_id`. Replaces any existing offer for this repo:
    /// changing your mind about the recipient is the expected case, not an error.
    pub async fn propose_transfer(&self, repo: &Repo, to_user_id: i64) -> Result<(), DbError> {
        if !self.user_exists(to_user_id).await? {
            return Err(DbError::NotFound);
        }
        if to_user_id == repo.owner_id {
            return Err(DbError::Conflict);
        }
        sqlx::query(&rebind(
            "INSERT INTO repo_transfers (repo_id, to_user_id, created_at) VALUES (?, ?, ?) \
             ON CONFLICT (repo_id) DO UPDATE SET to_user_id = ?, created_at = ?",
            self.kind,
        ))
        .bind(repo.id)
        .bind(to_user_id)
        .bind(now())
        .bind(to_user_id)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn user_exists(&self, user_id: i64) -> Result<bool, DbError> {
        let row = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT 1 FROM users WHERE id = ?",
            self.kind,
        ))
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    pub async fn cancel_transfer(&self, repo_id: i64) -> Result<(), DbError> {
        sqlx::query(&rebind("DELETE FROM repo_transfers WHERE repo_id = ?", self.kind))
            .bind(repo_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Withdraw the offer for `repo_id`, but only if it is addressed to
    /// `recipient_id`. `DbError::NotFound` means there was no such offer - which
    /// is also the answer when the offer is someone else's, so declining another
    /// user's offer cannot tell you it exists.
    pub async fn cancel_transfer_for(&self, repo_id: i64, recipient_id: i64) -> Result<(), DbError> {
        let res = sqlx::query(&rebind(
            "DELETE FROM repo_transfers WHERE repo_id = ? AND to_user_id = ?",
            self.kind,
        ))
        .bind(repo_id)
        .bind(recipient_id)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }

    /// The recipient of the pending offer for `repo_id`, if there is one.
    pub async fn find_transfer(&self, repo_id: i64) -> Result<Option<i64>, DbError> {
        let row = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT to_user_id FROM repo_transfers WHERE repo_id = ?",
            self.kind,
        ))
        .bind(repo_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id,)| id))
    }

    pub async fn list_transfers_to(&self, user_id: i64) -> Result<Vec<PendingTransfer>, DbError> {
        let rows = sqlx::query_as::<_, (i64, String, String)>(&rebind(
            "SELECT t.repo_id, u.username, r.name FROM repo_transfers t \
             JOIN repos r ON r.id = t.repo_id \
             JOIN users u ON u.id = r.owner_id \
             WHERE t.to_user_id = ? ORDER BY u.username, r.name",
            self.kind,
        ))
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(repo_id, owner, name)| PendingTransfer { repo_id, owner, name })
            .collect())
    }

    /// Hand `repo_id` to `recipient_id`, in one transaction and with no disk
    /// I/O: the repo's path is derived from its id, which does not change.
    ///
    /// `DbError::NotFound` means there is no offer for this repo addressed to
    /// this user. `DbError::Conflict` means the recipient already has a repo of
    /// that name. This is the only place a name collision is caught: propose
    /// deliberately does not check, because a 409 there would tell the sender
    /// whether the recipient owns a repo by that name - including a private one.
    pub async fn accept_transfer(&self, repo_id: i64, recipient_id: i64) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;

        // Consume the offer. Zero rows means it was never addressed to them, was
        // withdrawn, or was replaced. All three are "no such offer".
        let consumed = sqlx::query(&rebind(
            "DELETE FROM repo_transfers WHERE repo_id = ? AND to_user_id = ?",
            self.kind,
        ))
        .bind(repo_id)
        .bind(recipient_id)
        .execute(&mut *tx)
        .await?;
        if consumed.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(DbError::NotFound);
        }

        let (old_owner_id,) = sqlx::query_as::<_, (i64,)>(&rebind(
            "SELECT owner_id FROM repos WHERE id = ?",
            self.kind,
        ))
        .bind(repo_id)
        .fetch_one(&mut *tx)
        .await?;

        let res = sqlx::query(&rebind(
            "UPDATE repos SET owner_id = ? WHERE id = ?",
            self.kind,
        ))
        .bind(recipient_id)
        .bind(repo_id)
        .execute(&mut *tx)
        .await;
        if let Err(sqlx::Error::Database(e)) = &res
            && e.is_unique_violation()
        {
            // UNIQUE(owner_id, name): the recipient created this name after the
            // offer was made.
            tx.rollback().await?;
            return Err(DbError::Conflict);
        }
        res?;

        // The owner never holds a grant - upsert_collaborator refuses to create
        // that state, so accept must not create it either.
        sqlx::query(&rebind(
            "DELETE FROM collaborators WHERE repo_id = ? AND user_id = ?",
            self.kind,
        ))
        .bind(repo_id)
        .bind(recipient_id)
        .execute(&mut *tx)
        .await?;

        // The previous owner keeps write access. Without this, transferring a
        // private repo strips them of all access and only the recipient could
        // undo a mistake.
        sqlx::query(&rebind(
            "INSERT INTO collaborators (repo_id, user_id, role, created_at) \
             VALUES (?, ?, 'write', ?) \
             ON CONFLICT (repo_id, user_id) DO UPDATE SET role = 'write'",
            self.kind,
        ))
        .bind(repo_id)
        .bind(old_owner_id)
        .bind(now())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::mem_db;
    use crate::{Access, DbError};

    #[tokio::test]
    async fn propose_then_accept_moves_ownership_and_keeps_the_old_owner() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "private").await.unwrap();
        // An unrelated collaborator must survive the transfer untouched.
        db.upsert_collaborator(&repo, carol.id, Access::Read).await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), Some(bob.id));

        db.accept_transfer(repo.id, bob.id).await.unwrap();

        // Bob owns it and is Owner, not merely Admin.
        let (r, access) = db.find_repo_visible_to("bob", "site", Some(bob.id)).await.unwrap().unwrap();
        assert_eq!(r.owner_id, bob.id);
        assert_eq!(access, Access::Owner);

        // Alice keeps write access. Transferring a PRIVATE repo would otherwise
        // strip her of all access, so a mistake could only be undone by Bob.
        let (_, alice_access) = db.find_repo_visible_to("bob", "site", Some(alice.id)).await.unwrap().unwrap();
        assert_eq!(alice_access, Access::Write);

        // Carol is untouched.
        let (_, carol_access) = db.find_repo_visible_to("bob", "site", Some(carol.id)).await.unwrap().unwrap();
        assert_eq!(carol_access, Access::Read);

        // Bob holds no collaborator row: the owner never does.
        let roster = db.list_collaborators(repo.id).await.unwrap();
        assert!(roster.iter().all(|c| c.user_id != bob.id));

        // The offer is consumed.
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn accepting_clears_the_recipients_own_grant() {
        // The owner must not also hold a grant - upsert_collaborator already
        // refuses to create that state, so accept must not create it either.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();
        db.upsert_collaborator(&repo, bob.id, Access::Admin).await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        db.accept_transfer(repo.id, bob.id).await.unwrap();

        let roster = db.list_collaborators(repo.id).await.unwrap();
        assert!(roster.iter().all(|c| c.user_id != bob.id));
        let (_, access) = db.find_repo_visible_to("bob", "site", Some(bob.id)).await.unwrap().unwrap();
        assert_eq!(access, Access::Owner);
    }

    #[tokio::test]
    async fn offering_a_repo_to_a_user_who_does_not_exist_is_not_found() {
        // The foreign key would catch it anyway, but as an opaque Sqlx error -
        // a 500. propose_transfer is public API and must not make every caller
        // remember to resolve the username first.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        assert!(matches!(db.propose_transfer(&repo, 9999).await, Err(DbError::NotFound)));
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_collision_at_the_destination_is_caught_at_accept() {
        // propose_transfer no longer pre-checks the recipient's namespace - that
        // check had no visibility filter and let a sender learn whether the
        // recipient owns a private repo of the same name. The collision now
        // surfaces only at accept, where UNIQUE(owner_id, name) catches it and
        // it must surface as a Conflict, not a raw sqlx error.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        // Bob already has a repo of that name - propose still succeeds.
        db.create_repo(bob.id, "site", "public").await.unwrap();
        db.propose_transfer(&repo, bob.id).await.unwrap();

        assert!(matches!(db.accept_transfer(repo.id, bob.id).await, Err(DbError::Conflict)));
        // And nothing moved.
        let (r, _) = db.find_repo_visible_to("alice", "site", Some(alice.id)).await.unwrap().unwrap();
        assert_eq!(r.owner_id, alice.id);
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), Some(bob.id));
    }

    #[tokio::test]
    async fn only_the_named_recipient_can_accept() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        assert!(matches!(db.accept_transfer(repo.id, carol.id).await, Err(DbError::NotFound)));

        let (r, _) = db.find_repo_visible_to("alice", "site", Some(alice.id)).await.unwrap().unwrap();
        assert_eq!(r.owner_id, alice.id);
    }

    #[tokio::test]
    async fn proposing_again_replaces_the_offer() {
        // Changing your mind about the recipient is the expected case.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        db.propose_transfer(&repo, carol.id).await.unwrap();
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), Some(carol.id));
        // Bob's offer is gone, so he cannot accept.
        assert!(matches!(db.accept_transfer(repo.id, bob.id).await, Err(DbError::NotFound)));
    }

    #[tokio::test]
    async fn the_inbox_lists_offers_addressed_to_me() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = db.create_user("carol", "c@e.co", "p").await.unwrap();
        let mine = db.create_repo(alice.id, "site", "public").await.unwrap();
        let theirs = db.create_repo(alice.id, "other", "public").await.unwrap();

        db.propose_transfer(&mine, bob.id).await.unwrap();
        db.propose_transfer(&theirs, carol.id).await.unwrap();

        let inbox = db.list_transfers_to(bob.id).await.unwrap();
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].owner, "alice");
        assert_eq!(inbox[0].name, "site");
        assert_eq!(inbox[0].repo_id, mine.id);
    }

    #[tokio::test]
    async fn cancelling_removes_the_offer() {
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        db.cancel_transfer(repo.id).await.unwrap();
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), None);
        assert!(matches!(db.accept_transfer(repo.id, bob.id).await, Err(DbError::NotFound)));
    }

    #[tokio::test]
    async fn cancel_transfer_for_only_withdraws_the_named_recipients_offer() {
        // If the owner re-points the offer to a third party in the window
        // before a decline lands, the original recipient's decline must not be
        // able to delete the new recipient's offer.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let carol = db.create_user("carol", "c@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        assert!(matches!(
            db.cancel_transfer_for(repo.id, carol.id).await,
            Err(DbError::NotFound)
        ));
        // Bob's offer is untouched.
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), Some(bob.id));
    }

    #[tokio::test]
    async fn deleting_the_repo_reaps_its_pending_offer() {
        // ON DELETE CASCADE on repo_transfers.repo_id, which only fires because
        // Db::connect sets PRAGMA foreign_keys=ON.
        let db = mem_db().await;
        let alice = db.create_user("alice", "a@e.co", "p").await.unwrap();
        let bob = db.create_user("bob", "b@e.co", "p").await.unwrap();
        let repo = db.create_repo(alice.id, "site", "public").await.unwrap();

        db.propose_transfer(&repo, bob.id).await.unwrap();
        db.delete_repo(repo.id).await.unwrap();
        assert_eq!(db.find_transfer(repo.id).await.unwrap(), None);
        assert!(db.list_transfers_to(bob.id).await.unwrap().is_empty());
    }
}
