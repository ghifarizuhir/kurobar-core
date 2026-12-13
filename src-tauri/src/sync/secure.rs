//! Desktop config protection: the sync config is sealed with a random key
//! kept in the OS keyring (Secret Service on Linux, Credential Manager on
//! Windows).
//!
//! If the keyring is unavailable on a fresh install, a 0600 device key file is
//! used instead so pairing still works. An existing sealed config is never
//! re-keyed behind the user's back; a keyring failure then surfaces as a sync
//! error instead of silently losing the space keys.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use kurobar_client::config::ConfigProtector;
use kurobar_protocol::crypto::{
    b64_decode, b64_encode, b64_to_32, decrypt_payload, encrypt_payload, random_bytes,
};

const KEYRING_SERVICE: &str = "kurobar-sync";
const KEYRING_USER: &str = "config-protector-v1";
const FILE_KEY: &str = "sync.key";
const AAD: &[u8] = b"kurobar-sync-config-v1";

pub fn install(config_dir: &Path) {
    let protector = DesktopProtector::new(config_dir.to_path_buf());
    kurobar_client::config::install_protector(Box::new(protector));
}

struct DesktopProtector {
    config_dir: PathBuf,
    service: &'static str,
    user: &'static str,
    fallback: AtomicBool,
}

impl DesktopProtector {
    fn new(config_dir: PathBuf) -> Self {
        Self::with_entry(config_dir, KEYRING_SERVICE, KEYRING_USER)
    }

    fn with_entry(config_dir: PathBuf, service: &'static str, user: &'static str) -> Self {
        Self {
            config_dir,
            service,
            user,
            fallback: AtomicBool::new(false),
        }
    }

    fn key(&self) -> Result<[u8; 32], String> {
        // A fallback key, once created, stays authoritative so an existing
        // sealed config can always be reopened.
        if let Some(key) = read_file_key(&self.config_dir)? {
            self.fallback.store(true, Ordering::Relaxed);
            return Ok(key);
        }
        match keyring_key(self.service, self.user) {
            Ok(key) => Ok(key),
            Err(error) => {
                if existing_config_is_sealed(&self.config_dir) {
                    return Err(format!(
                        "OS keyring is unavailable and this sync config was sealed with a keyring key: {error}"
                    ));
                }
                self.fallback.store(true, Ordering::Relaxed);
                write_file_key(&self.config_dir, error)
            }
        }
    }
}

impl ConfigProtector for DesktopProtector {
    fn label(&self) -> &'static str {
        if self.fallback.load(Ordering::Relaxed) {
            "device-key-file"
        } else {
            "os-keyring"
        }
    }

    fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let key = self.key()?;
        let (nonce, ciphertext) = encrypt_payload(&key, AAD, plaintext)?;
        let mut sealed = b64_decode(&nonce)?;
        sealed.extend_from_slice(&b64_decode(&ciphertext)?);
        Ok(sealed)
    }

    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        if sealed.len() <= 24 {
            return Err("sealed config is too short".into());
        }
        let key = self.key()?;
        let (nonce, ciphertext) = sealed.split_at(24);
        decrypt_payload(&key, AAD, &b64_encode(nonce), &b64_encode(ciphertext))
    }
}

fn existing_config_is_sealed(config_dir: &Path) -> bool {
    match fs::read(config_dir.join("sync.json")) {
        Ok(bytes) => bytes.starts_with(kurobar_client::config::CONFIG_MAGIC),
        Err(_) => false,
    }
}

fn keyring_key(service: &str, user: &str) -> Result<[u8; 32], String> {
    let entry = keyring::Entry::new(service, user).map_err(|error| error.to_string())?;
    match entry.get_password() {
        Ok(value) => b64_to_32(&value, "keyring config key"),
        Err(keyring::Error::NoEntry) => {
            let key: [u8; 32] = random_bytes();
            entry
                .set_password(&b64_encode(&key))
                .map_err(|error| format!("store config key in OS keyring: {error}"))?;
            Ok(key)
        }
        Err(error) => Err(format!("read config key from OS keyring: {error}")),
    }
}

fn read_file_key(config_dir: &Path) -> Result<Option<[u8; 32]>, String> {
    let path = config_dir.join(FILE_KEY);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("read sync key file: {error}")),
    };
    let key = bytes
        .try_into()
        .map_err(|_| "sync key file must be 32 bytes".to_string())?;
    Ok(Some(key))
}

fn write_file_key(config_dir: &Path, keyring_error: String) -> Result<[u8; 32], String> {
    fs::create_dir_all(config_dir).map_err(|error| error.to_string())?;
    let key: [u8; 32] = random_bytes();
    let path = config_dir.join(FILE_KEY);
    fs::write(&path, key).map_err(|error| format!("write sync key file: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    eprintln!("kurobar sync: OS keyring unavailable ({keyring_error}); sealed with {FILE_KEY}");
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an unlocked OS keyring"]
    fn keyring_round_trip() {
        let dir = std::env::temp_dir().join(format!("kurobar-keyring-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let protector =
            DesktopProtector::with_entry(dir.clone(), "kurobar-sync-test", "config-protector-v1");
        let sealed = protector.seal(b"space-secret").unwrap();
        assert!(!sealed.windows(13).any(|window| window == b"space-secret"));
        assert_eq!(protector.open(&sealed).unwrap(), b"space-secret");
        assert_eq!(protector.label(), "os-keyring");
        if let Ok(entry) = keyring::Entry::new("kurobar-sync-test", "config-protector-v1") {
            let _ = entry.delete_credential();
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_key_is_created_when_requested() {
        let dir = std::env::temp_dir().join(format!("kurobar-filekey-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let first = write_file_key(&dir, "test".into()).unwrap();
        assert_eq!(read_file_key(&dir).unwrap().unwrap(), first);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join(FILE_KEY))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
