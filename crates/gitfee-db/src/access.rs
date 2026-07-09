use crate::repo::Repo;

/// Ordered so that `>= Access::Read` and `>= Access::Write` are the access checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    None,
    Read,
    Write,
    Admin,
}

impl Access {
    /// The value stored in `collaborators.role`. `None` is the absence of a
    /// grant and therefore has no stored representation.
    pub fn as_role_str(self) -> Option<&'static str> {
        match self {
            Access::None => None,
            Access::Read => Some("read"),
            Access::Write => Some("write"),
            Access::Admin => Some("admin"),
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

pub fn access_level(repo: &Repo, viewer: Option<i64>) -> Access {
    match viewer {
        Some(id) if id == repo.owner_id => Access::Admin,
        _ if repo.visibility == "public" => Access::Read,
        _ => Access::None,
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
    fn owner_is_admin_regardless_of_visibility() {
        assert_eq!(access_level(&repo("public"), Some(7)), Access::Admin);
        assert_eq!(access_level(&repo("private"), Some(7)), Access::Admin);
    }

    #[test]
    fn public_is_readable_by_anyone() {
        assert_eq!(access_level(&repo("public"), None), Access::Read);
        assert_eq!(access_level(&repo("public"), Some(99)), Access::Read);
    }

    #[test]
    fn private_is_invisible_to_everyone_else() {
        assert_eq!(access_level(&repo("private"), None), Access::None);
        assert_eq!(access_level(&repo("private"), Some(99)), Access::None);
    }

    #[test]
    fn levels_are_ordered() {
        assert!(Access::Read > Access::None);
        assert!(Access::Write > Access::Read);
        assert!(Access::Admin > Access::Write);
    }

    #[test]
    fn owner_may_write_others_may_not() {
        assert!(access_level(&repo("public"), Some(7)) >= Access::Write);
        assert!(access_level(&repo("public"), Some(99)) < Access::Write);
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
}
