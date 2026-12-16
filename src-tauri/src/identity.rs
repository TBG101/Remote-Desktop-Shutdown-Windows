use std::fs;
use std::path::Path;

use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_ED25519};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::CertificateDer;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const IDENTITY_FILE_NAME: &str = "device_identity.json";
const IDENTITY_TEMP_FILE_NAME: &str = "device_identity.json.tmp";

/// Persistent cryptographic device identity backed by an Ed25519 key pair and
/// self-signed X.509 certificate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceIdentity {
    pub private_key_pem: String,
    pub certificate_pem: String,
    pub fingerprint: String,
}

/// Computes the SHA-256 fingerprint of a DER-encoded X.509 certificate as a
/// 64-character uppercase hexadecimal string.
pub fn fingerprint_from_cert_der(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02X}");
    }
    out
}

/// Generates a new Ed25519 key pair and self-signed certificate.
pub fn generate_identity() -> Result<DeviceIdentity, String> {
    let key_pair =
        KeyPair::generate_for(&PKCS_ED25519).map_err(|e| format!("Keygen failed: {e}"))?;

    let mut params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "RemoteControl Device");
    params.distinguished_name = dn;

    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| format!("Certificate self-signing failed: {e}"))?;

    let fingerprint = fingerprint_from_cert_der(cert.der().as_ref());

    Ok(DeviceIdentity {
        private_key_pem: key_pair.serialize_pem(),
        certificate_pem: cert.pem(),
        fingerprint,
    })
}

fn validate_identity(identity: &DeviceIdentity) -> bool {
    if KeyPair::from_pem(&identity.private_key_pem).is_err() {
        return false;
    }

    let Ok(cert_der) = CertificateDer::from_pem_slice(identity.certificate_pem.as_bytes()) else {
        return false;
    };

    fingerprint_from_cert_der(cert_der.as_ref()) == identity.fingerprint
}

fn persist_identity(app_data_dir: &Path, identity: &DeviceIdentity) -> Result<(), String> {
    fs::create_dir_all(app_data_dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;

    let temp_path = app_data_dir.join(IDENTITY_TEMP_FILE_NAME);
    let final_path = app_data_dir.join(IDENTITY_FILE_NAME);

    let json = serde_json::to_string_pretty(identity)
        .map_err(|e| format!("Failed to serialize device identity: {e}"))?;

    fs::write(&temp_path, json.as_bytes())
        .map_err(|e| format!("Failed to write temp device identity: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(&temp_path, perms)
            .map_err(|e| format!("Failed to set permissions on device identity: {e}"))?;
    }

    fs::rename(&temp_path, &final_path)
        .map_err(|e| format!("Failed to persist device identity: {e}"))?;

    Ok(())
}

/// Loads the persisted device identity from `app_data_dir`, or generates and
/// persists a new one if missing or corrupted.
pub fn load_or_create_identity(app_data_dir: &Path) -> Result<DeviceIdentity, String> {
    let path = app_data_dir.join(IDENTITY_FILE_NAME);
    if path.exists() {
        match fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<DeviceIdentity>(&raw).ok())
        {
            Some(identity) if validate_identity(&identity) => {
                log::debug!(
                    "Loaded device identity (fp={})",
                    crate::logging::short_fp(&identity.fingerprint)
                );
                return Ok(identity);
            }
            _ => {
                log::warn!(
                    "Existing device identity at {} is invalid or corrupted; regenerating",
                    path.display()
                );
            }
        }
    }

    let identity = generate_identity()?;
    persist_identity(app_data_dir, &identity)?;
    log::info!(
        "Generated new device identity (fp={})",
        crate::logging::short_fp(&identity.fingerprint)
    );
    Ok(identity)
}

/// Managed Tauri state holding this device's cryptographic identity.
pub struct IdentityState {
    identity: DeviceIdentity,
}

impl IdentityState {
    pub fn new(identity: DeviceIdentity) -> Self {
        Self { identity }
    }

    pub fn fingerprint(&self) -> &str {
        &self.identity.fingerprint
    }

    #[allow(dead_code)]
    pub fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }
}

#[tauri::command]
pub fn get_device_fingerprint(state: tauri::State<'_, IdentityState>) -> String {
    state.fingerprint().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("rdesk_identity_test_{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn generates_valid_ed25519_identity_and_fingerprint() {
        let identity = generate_identity().expect("identity generation should succeed");

        assert!(identity
            .private_key_pem
            .starts_with("-----BEGIN PRIVATE KEY-----"));
        assert!(identity
            .certificate_pem
            .starts_with("-----BEGIN CERTIFICATE-----"));
        assert_eq!(identity.fingerprint.len(), 64);
        assert!(identity
            .fingerprint
            .chars()
            .all(|c| matches!(c, '0'..='9' | 'A'..='F')));
        assert!(validate_identity(&identity));
    }

    #[test]
    fn persists_and_reloads_same_identity() {
        let dir = unique_temp_dir();

        let first = load_or_create_identity(&dir).expect("initial create should succeed");
        let second = load_or_create_identity(&dir).expect("reload should succeed");

        assert_eq!(first, second);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn regenerates_when_corrupted() {
        let dir = unique_temp_dir();
        fs::create_dir_all(&dir).expect("temp dir creation should succeed");
        let path = dir.join(IDENTITY_FILE_NAME);

        // Invalid JSON
        fs::write(&path, "{not valid json").expect("write invalid json");
        let recovered = load_or_create_identity(&dir).expect("should recover from invalid JSON");
        assert!(validate_identity(&recovered));

        // Valid JSON but tampered fingerprint
        let mut tampered = recovered.clone();
        tampered.fingerprint = "0".repeat(64);
        fs::write(
            &path,
            serde_json::to_string(&tampered).expect("serialize tampered"),
        )
        .expect("write tampered");

        let regenerated =
            load_or_create_identity(&dir).expect("should regenerate on tampered fingerprint");
        assert!(validate_identity(&regenerated));
        assert_ne!(regenerated.fingerprint, tampered.fingerprint);

        // Newly persisted file should now reload cleanly
        let reloaded = load_or_create_identity(&dir).expect("reload after regen");
        assert_eq!(regenerated, reloaded);

        let _ = fs::remove_dir_all(&dir);
    }
}
