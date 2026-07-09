use russh::keys::ssh_key::{self, LineEnding};
use russh::keys::{Algorithm, PrivateKey};
use std::path::Path;

/// Load the ed25519 host key from `path`, generating and persisting it (0600)
/// on first run.
pub fn load_or_generate(path: &Path) -> std::io::Result<PrivateKey> {
    if let Ok(text) = std::fs::read_to_string(path) {
        match PrivateKey::from_openssh(&text) {
            Ok(key) => return Ok(key),
            // the file exists but isn't a valid key (truncated, corrupted, etc);
            // remove it so the generate-and-create_new path below can run.
            Err(_) => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut rng = ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng);
    let key = PrivateKey::random(&mut rng, Algorithm::Ed25519).map_err(std::io::Error::other)?;
    let openssh = key
        .to_openssh(LineEnding::LF)
        .map_err(std::io::Error::other)?;
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(openssh.as_bytes())?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, openssh.as_bytes())?;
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
