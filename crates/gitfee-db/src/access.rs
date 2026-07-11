use crate::repo::Repo;

/// Ordered so that `>= Access::Read`, `>= Access::Write`, and `>= Access::Owner`
/// are the access checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    None,
    Read,
    Write,
    Admin,
    Owner,
}

impl Access {
    /// The value stored in `collaborators.role`. `None` is the absence of a
    /// grant and `Owner` is derived from `repos.owner_id`, so neither has a
    /// stored representation — but `Owner` still has a name on the wire.
    pub fn as_role_str(self) -> Option<&'static str> {
        match self {
            Access::None => None,
            Access::Read => Some("read"),
            Access::Write => Some("write"),
            Access::Admin => Some("admin"),
            Access::Owner => Some("owner"),
        }
    }

    /// Parse a stored role. An unrecognised value yields `None`, so a corrupt
    /// row grants nothing instead of defaulting to read.
    pub fn from_role_str(s: &str) -> Option<Access> {
        match s {
            "read" => Some(Access::Read),
            "write" => Some(Access::Write),
            "admin" => Some(Access::Admin),
            _ => None,
        }
    }
}

/// The whole authorization policy. Every transport reaches a decision through
/// this one function.
pub fn access_level(repo: &Repo, viewer: Option<i64>, collab: Option<Access>) -> Access {
    match viewer {
        Some(id) if id == repo.owner_id => Access::Owner,
        Some(_) => base(repo).max(collab.unwrap_or(Access::None)),
        None => base(repo),
    }
}

/// What a viewer gets from visibility alone, before any grant.
fn base(repo: &Repo) -> Access {
    if repo.visibility == "public" {
        Access::Read
    } else {
        Access::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::Repo;

    fn repo(visibility: &str) -> Repo {
        Repo {
            id: 1,
            owner_id: 7,
            owner: "alice".into(),
            name: "site".into(),
            visibility: visibility.into(),
        }
    }

    #[test]
    fn owner_is_owner_regardless_of_visibility() {
        assert_eq!(access_level(&repo("public"), Some(7), None), Access::Owner);
        assert_eq!(access_level(&repo("private"), Some(7), None), Access::Owner);
    }

    #[test]
    fn public_is_readable_by_anyone() {
        assert_eq!(access_level(&repo("public"), None, None), Access::Read);
        assert_eq!(access_level(&repo("public"), Some(99), None), Access::Read);
    }

    #[test]
    fn private_is_invisible_to_everyone_else() {
        assert_eq!(access_level(&repo("private"), None, None), Access::None);
        assert_eq!(access_level(&repo("private"), Some(99), None), Access::None);
    }

    #[test]
    fn levels_are_ordered() {
        assert!(Access::Read > Access::None);
        assert!(Access::Write > Access::Read);
        assert!(Access::Admin > Access::Write);
    }

    #[test]
    fn owner_may_write_others_may_not() {
        assert!(access_level(&repo("public"), Some(7), None) >= Access::Write);
        assert!(access_level(&repo("public"), Some(99), None) < Access::Write);
    }

    #[test]
    fn role_strings_round_trip_and_reject_junk() {
        for a in [Access::Read, Access::Write, Access::Admin] {
            assert_eq!(Access::from_role_str(a.as_role_str().unwrap()), Some(a));
        }
        // `None` is the absence of a grant, so it has no stored representation.
        assert_eq!(Access::None.as_role_str(), None);
        // Anything unrecognised fails closed rather than defaulting to read.
        assert_eq!(Access::from_role_str("owner"), None);
        assert_eq!(Access::from_role_str("READ"), None);
        assert_eq!(Access::from_role_str(""), None);
    }

    #[test]
    fn a_grant_raises_access() {
        assert_eq!(access_level(&repo("private"), Some(99), Some(Access::Read)), Access::Read);
        assert_eq!(access_level(&repo("private"), Some(99), Some(Access::Write)), Access::Write);
        assert_eq!(access_level(&repo("private"), Some(99), Some(Access::Admin)), Access::Admin);
    }

    #[test]
    fn a_grant_never_lowers_access() {
        // A read grant on a public repo is a no-op, never a downgrade.
        assert_eq!(access_level(&repo("public"), Some(99), Some(Access::Read)), Access::Read);
        // And an absent grant leaves the visibility baseline untouched.
        assert_eq!(access_level(&repo("public"), Some(99), None), Access::Read);
        // An explicit zero grant is the identity for `max`, not a downgrade.
        // This is the case that discriminates `base.max(grant)` from the
        // naive `grant.unwrap_or(base)`.
        assert_eq!(access_level(&repo("public"), Some(99), Some(Access::None)), Access::Read);
        assert_eq!(access_level(&repo("private"), Some(99), Some(Access::None)), Access::None);
    }

    #[test]
    fn owner_outranks_any_row() {
        // Even a stray `read` row for the owner cannot demote them.
        assert_eq!(access_level(&repo("private"), Some(7), Some(Access::Read)), Access::Owner);
    }

    #[test]
    fn anonymous_is_unaffected_by_grants() {
        // No viewer id means no row could have matched; a grant is meaningless.
        assert_eq!(access_level(&repo("private"), None, Some(Access::Admin)), Access::None);
        assert_eq!(access_level(&repo("public"), None, Some(Access::Admin)), Access::Read);
    }

    #[test]
    fn owner_outranks_admin() {
        assert!(Access::Owner > Access::Admin);
    }

    #[test]
    fn the_owner_is_owner_not_admin() {
        // The whole point: an admin collaborator and the owner must be
        // distinguishable, or an admin could delete a repo they do not own.
        assert_eq!(access_level(&repo("public"), Some(7), None), Access::Owner);
        assert_eq!(access_level(&repo("private"), Some(7), None), Access::Owner);
        assert_eq!(
            access_level(&repo("private"), Some(99), Some(Access::Admin)),
            Access::Admin
        );
    }

    #[test]
    fn owner_is_derivable_but_not_storable() {
        assert_eq!(Access::Owner.as_role_str(), Some("owner"));
        // Symmetric with Access::None: it has a name on the wire but no row in
        // the collaborators table. A grant of "owner" must be unrepresentable.
        assert_eq!(Access::from_role_str("owner"), None);
    }

    #[test]
    fn an_admin_grant_cannot_reach_owner() {
        // max() must not let a grant climb past the level visibility+grant can
        // produce. Only owning the repo yields Owner.
        assert!(access_level(&repo("public"), Some(99), Some(Access::Admin)) < Access::Owner);
    }
}
