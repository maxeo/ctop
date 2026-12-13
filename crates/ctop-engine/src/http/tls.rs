//! TLS come lo usa il client Docker (REQ-2): con `DOCKER_TLS_VERIFY` impostata il certificato del motore si
//! verifica con `ca.pem`; i file `ca.pem`, `cert.pem` e `key.pem` stanno in `DOCKER_CERT_PATH` (altrimenti
//! `~/.docker`); con `https://` senza `DOCKER_TLS_VERIFY` la connessione è cifrata ma il certificato non si
//! verifica, come `docker --tls`. Verso GitHub (capitolo 9) si usano le autorità di `webpki-roots`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use rustls::ClientConfig;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, RootCertStore, SignatureScheme};

/// Come collegarsi in TLS al motore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlsSettings {
    /// Verificare il certificato del motore con `ca.pem` (`DOCKER_TLS_VERIFY`).
    pub verify: bool,
    /// Cartella dei certificati.
    pub cert_dir: PathBuf,
}

/// Le impostazioni TLS per un indirizzo, dalle variabili d'ambiente (`env`) e dalla cartella home; `None` se la
/// connessione non usa TLS. `scheme_tls` è vero per `https://`.
pub fn tls_settings(
    scheme_tls: bool,
    env: &dyn Fn(&str) -> Option<String>,
    home: Option<&Path>,
) -> Option<TlsSettings> {
    let verify = env("DOCKER_TLS_VERIFY").is_some_and(|v| !v.is_empty());
    if !verify && !scheme_tls {
        return None;
    }
    let cert_dir = match env("DOCKER_CERT_PATH").filter(|v| !v.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => home.map(|h| h.join(".docker")).unwrap_or_default(),
    };
    Some(TlsSettings { verify, cert_dir })
}

// ring e non aws-lc-rs: compila con un compilatore C qualunque, anche per linux-arm (REQ-201).
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

/// La configurazione rustls per il motore.
pub fn engine_config(s: &TlsSettings) -> Result<Arc<ClientConfig>, String> {
    let builder = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?;
    let ca = s.cert_dir.join("ca.pem");
    let builder = if s.verify {
        let mut roots = RootCertStore::empty();
        for cert in CertificateDer::pem_file_iter(&ca).map_err(|e| format!("{}: {e}", ca.display()))? {
            roots.add(cert.map_err(|e| format!("{}: {e}", ca.display()))?).map_err(|e| e.to_string())?;
        }
        builder.with_root_certificates(roots)
    } else {
        builder.dangerous().with_custom_certificate_verifier(Arc::new(NoVerify(provider())))
    };
    let (cert, key) = (s.cert_dir.join("cert.pem"), s.cert_dir.join("key.pem"));
    let config = if cert.is_file() && key.is_file() {
        let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&cert)
            .map_err(|e| format!("{}: {e}", cert.display()))?
            .collect::<Result<_, _>>()
            .map_err(|e| format!("{}: {e}", cert.display()))?;
        let key = PrivateKeyDer::from_pem_file(&key).map_err(|e| format!("{}: {e}", key.display()))?;
        builder.with_client_auth_cert(chain, key).map_err(|e| e.to_string())?
    } else {
        builder.with_no_client_auth()
    };
    Ok(Arc::new(config))
}

/// La configurazione rustls verso GitHub.
pub fn web_config() -> Arc<ClientConfig> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map(|b| b.with_root_certificates(roots).with_no_client_auth());
    Arc::new(config.unwrap_or_else(|_| {
        ClientConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("TLS 1.3 is supported by ring")
            .with_root_certificates(RootCertStore::empty())
            .with_no_client_auth()
    }))
}

/// Accetta qualunque certificato (TLS senza `DOCKER_TLS_VERIFY`), verificando solo le firme dello scambio.
#[derive(Debug)]
struct NoVerify(Arc<CryptoProvider>);

impl ServerCertVerifier for NoVerify {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_2_tls_follows_docker_tls_verify_and_docker_cert_path() {
        let none = |_: &str| None;
        assert_eq!(tls_settings(false, &none, Some(Path::new("/home/u"))), None);
        let verify = |k: &str| match k {
            "DOCKER_TLS_VERIFY" => Some("1".to_string()),
            "DOCKER_CERT_PATH" => Some("/certs".to_string()),
            _ => None,
        };
        assert_eq!(
            tls_settings(false, &verify, None),
            Some(TlsSettings { verify: true, cert_dir: PathBuf::from("/certs") })
        );
        assert_eq!(
            tls_settings(true, &none, Some(Path::new("/home/u"))),
            Some(TlsSettings { verify: false, cert_dir: PathBuf::from("/home/u").join(".docker") })
        );
    }

    #[test]
    fn req_2_missing_ca_is_an_error_with_the_path() {
        let s = TlsSettings { verify: true, cert_dir: PathBuf::from("does-not-exist-ctop-rs") };
        let err = engine_config(&s).unwrap_err();
        assert!(err.contains("ca.pem"), "{err}");
        let insecure = TlsSettings { verify: false, cert_dir: PathBuf::from("does-not-exist-ctop-rs") };
        assert!(engine_config(&insecure).is_ok());
        let _ = web_config();
    }
}
