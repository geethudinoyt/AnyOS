use std::path::PathBuf;

/// AnyOS keeps one SSH keypair for the machines it creates, so a user can get
/// a shell (and we can offer "Open terminal" later) without ever typing a
/// password. Generated on first use with the OpenSSH that ships with Windows.
pub fn key_dir() -> PathBuf {
    crate::store::data_dir().join("keys")
}

pub fn private_key_path() -> PathBuf {
    key_dir().join("id_ed25519")
}

/// Returns the public key line, generating the pair if needed.
pub fn ensure_keypair() -> Option<String> {
    let dir = key_dir();
    let _ = std::fs::create_dir_all(&dir);
    let priv_path = private_key_path();
    let pub_path = dir.join("id_ed25519.pub");

    if !pub_path.exists() {
        let ok = std::process::Command::new("ssh-keygen")
            .args([
                "-q",
                "-t",
                "ed25519",
                "-N",
                "",
                "-C",
                "anyos",
                "-f",
            ])
            .arg(&priv_path)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return None;
        }
    }

    std::fs::read_to_string(pub_path).ok().map(|s| s.trim().to_string())
}
