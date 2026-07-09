use russh::keys::ssh_key::{self, LineEnding};
use russh::keys::{Algorithm, PrivateKey};
use std::path::Path;

/// Load the ed25519 host key from `path`, generating and persisting it (0600)
/// on first run.
pub fn load_or_generate(path: &Path) -> std::io::Result<PrivateKey> {
    if let Ok(text) = std::fs::read_to_string(path)
        && let Ok(key) = PrivateKey::from_openssh(&text)
    {
        return Ok(key);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut rng = ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng);
    let key = PrivateKey::random(&mut rng, Algorithm::Ed25519).map_err(std::io::Error::other)?;
    let openssh = key
        .to_openssh(LineEnding::LF)
        .map_err(std::io::Error::other)?;
    std::fs::write(path, openssh.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_then_reloads_the_same_key() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("host_ed25519");
        let a = load_or_generate(&path).unwrap();
        let b = load_or_generate(&path).unwrap(); // second call loads, not regenerates
        assert_eq!(
            a.public_key().fingerprint(Default::default()),
            b.public_key().fingerprint(Default::default())
        );
    }
}
