//! The phone camera page's HTTPS certificate: phones only open the camera on a secure page, and
//! a page on a computer in the room can't get a certificate a phone already trusts. So
//! Lumencast makes its own (self-signed) the first time and keeps it in the data folder: the
//! phone's "Proceed" is then remembered across runs. It names this computer's addresses; when
//! the computer turns up on a new address, a new certificate names the old ones and the new one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// The folder in the data folder that holds the certificate.
pub const CERT_DIR: &str = "phone-camera";
const CERT_FILE: &str = "cert.pem";
const KEY_FILE: &str = "key.pem";
const NAMES_FILE: &str = "names.txt";
/// Most addresses one certificate names (the newest are kept).
const MAX_NAMES: usize = 24;
/// Years the certificate is valid.
const YEARS: i32 = 10;

/// A certificate and its private key, as DER.
#[derive(Clone, Debug)]
pub struct Identity {
    pub cert: Vec<u8>,
    pub key: Vec<u8>,
    /// The addresses and host names the certificate names.
    pub names: Vec<String>,
    /// The same certificate and key as PEM text, as saved.
    cert_pem: String,
    key_pem: String,
}

fn paths(data_dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let dir = data_dir.join(CERT_DIR);
    (dir.join(CERT_FILE), dir.join(KEY_FILE), dir.join(NAMES_FILE))
}

/// The names a certificate for this computer should carry: `localhost`, `127.0.0.1` and `ips`.
pub fn wanted_names(ips: &[std::net::IpAddr]) -> Vec<String> {
    let mut names = vec!["localhost".to_string(), "127.0.0.1".to_string()];
    for ip in ips {
        let s = ip.to_string();
        if !names.contains(&s) {
            names.push(s);
        }
    }
    names
}

/// The stored certificate when it names everything in `wanted`; otherwise a new one naming
/// `wanted` and the stored names, saved for next time.
pub fn load_or_create(data_dir: &Path, wanted: &[String]) -> Result<Identity, String> {
    let stored = load(data_dir);
    if let Some(id) = &stored {
        if wanted.iter().all(|w| id.names.contains(w)) {
            return Ok(id.clone());
        }
    }
    let mut names: Vec<String> = wanted.to_vec();
    for old in stored.map(|s| s.names).unwrap_or_default() {
        if !names.contains(&old) {
            names.push(old);
        }
    }
    names.truncate(MAX_NAMES);
    let id = generate(&names)?;
    save(data_dir, &id)?;
    log::info!("phone camera: made a new HTTPS certificate for {}", id.names.join(", "));
    Ok(id)
}

/// The certificate saved in the data folder, if it is there and readable.
pub fn load(data_dir: &Path) -> Option<Identity> {
    let (cert_path, key_path, names_path) = paths(data_dir);
    let (cert_pem, key_pem) = (std::fs::read_to_string(cert_path).ok()?, std::fs::read_to_string(key_path).ok()?);
    let cert = CertificateDer::from_pem_slice(cert_pem.as_bytes()).ok()?;
    let key = PrivateKeyDer::from_pem_slice(key_pem.as_bytes()).ok()?;
    let names = std::fs::read_to_string(names_path).ok()?;
    let names: Vec<String> = names.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    Some(Identity { cert: cert.to_vec(), key: key.secret_der().to_vec(), names, cert_pem, key_pem })
}

/// A new self-signed certificate naming `names`.
pub fn generate(names: &[String]) -> Result<Identity, String> {
    let fail = |e: rcgen::Error| format!("could not make the phone camera's certificate: {e}");
    let key = rcgen::KeyPair::generate().map_err(fail)?;
    let mut params = rcgen::CertificateParams::new(names.to_vec()).map_err(fail)?;
    params.distinguished_name.push(rcgen::DnType::CommonName, "Lumencast phone camera");
    params.distinguished_name.push(rcgen::DnType::OrganizationName, "Lumencast");
    let year: i32 = jiff::ZonedDateTime::now().year().into();
    params.not_before = rcgen::date_time_ymd(year - 1, 1, 1);
    params.not_after = rcgen::date_time_ymd(year + YEARS, 1, 1);
    let cert = params.self_signed(&key).map_err(fail)?;
    Ok(Identity {
        cert: cert.der().to_vec(),
        key: key.serialize_der(),
        names: names.to_vec(),
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
    })
}

fn save(data_dir: &Path, id: &Identity) -> Result<(), String> {
    let (cert_path, key_path, names_path) = paths(data_dir);
    let fail = |e: std::io::Error| format!("could not save the phone camera's certificate: {e}");
    std::fs::create_dir_all(data_dir.join(CERT_DIR)).map_err(fail)?;
    std::fs::write(&cert_path, &id.cert_pem).map_err(fail)?;
    write_private(&key_path, id.key_pem.as_bytes()).map_err(fail)?;
    std::fs::write(&names_path, id.names.join("\n") + "\n").map_err(fail)
}

/// Writes a file only this user can read.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

/// The TLS algorithms: *ring*'s, already in the tree. rustls now prefers aws-lc-rs for its
/// post-quantum key exchange, but that needs a C toolchain to build; a camera page on the room's
/// Wi-Fi is well served by the classic algorithms.
#[allow(deprecated)]
pub fn crypto() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// The TLS settings the phone camera server answers with.
pub fn server_config(id: &Identity) -> Result<Arc<rustls::ServerConfig>, String> {
    let provider = crypto();
    let key = PrivateKeyDer::try_from(id.key.clone()).map_err(|e| format!("the certificate's key is unusable: {e}"))?;
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(id.cert.clone())], key)
        .map_err(|e| format!("the phone camera's certificate is unusable: {e}"))?;
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lumencast-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_certificate_is_made_once_and_reused() {
        let dir = temp_dir("cert");
        let lan: std::net::IpAddr = "192.168.1.20".parse().unwrap();
        let names = wanted_names(&[lan]);
        assert_eq!(names, ["localhost", "127.0.0.1", "192.168.1.20"]);
        let first = load_or_create(&dir, &names).unwrap();
        server_config(&first).unwrap();
        let again = load_or_create(&dir, &names).unwrap();
        assert_eq!(first.cert, again.cert, "reused across runs, so the phone's Proceed is remembered");
        assert_eq!(first.key, again.key);
        let fewer = load_or_create(&dir, &names[..2]).unwrap();
        assert_eq!(first.cert, fewer.cert, "a subset of the names needs no new certificate");

        let moved = wanted_names(&["10.0.0.7".parse().unwrap()]);
        let new = load_or_create(&dir, &moved).unwrap();
        assert_ne!(new.cert, first.cert, "a new address needs a new certificate");
        assert!(new.names.contains(&"10.0.0.7".to_string()) && new.names.contains(&"192.168.1.20".to_string()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(CERT_DIR).join(KEY_FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "only this user can read the key");
        }
        std::fs::write(dir.join(CERT_DIR).join(CERT_FILE), "garbage").unwrap();
        let fresh = load_or_create(&dir, &moved).unwrap();
        server_config(&fresh).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
