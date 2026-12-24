//! The listening checks and the TLS configuration (RemoteApi.md Internal Logic 1.2–1.4, 13.1).

use std::net::IpAddr;
use std::sync::Arc;

use ordin_types::num::Sha256Hex;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig};
use sha2::{Digest, Sha256};

use crate::error::RemoteApiError;

/// Loopback, RFC 1918 IPv4 (`10/8`, `172.16/12`, `192.168/16`) or RFC 4193 IPv6 (`fc00::/7`).
// spec: ordin-desktop/components/RemoteApi#RAPI_ADDRESS_NOT_PRIVATE
pub(crate) fn is_private(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private(),
        IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

/// The parsed certificate chain and key, and the leaf's fingerprint.
pub(crate) struct Material {
    pub(crate) chain: Vec<CertificateDer<'static>>,
    pub(crate) key: PrivateKeyDer<'static>,
    pub(crate) fingerprint: Sha256Hex,
}

/// Parses the chain (first certificate is the leaf) and the key; any failure is `TlsMaterialInvalid`.
pub(crate) fn material(chain_pem: &str, key_pem: &str) -> Result<Material, RemoteApiError> {
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(chain_pem.as_bytes())
        .collect::<Result<_, _>>()
        .map_err(|_| RemoteApiError::TlsMaterialInvalid)?;
    let leaf = chain.first().ok_or(RemoteApiError::TlsMaterialInvalid)?;
    let digest: [u8; 32] = Sha256::digest(leaf.as_ref()).into();
    let key = PrivateKeyDer::from_pem_slice(key_pem.as_bytes())
        .map_err(|_| RemoteApiError::TlsMaterialInvalid)?;
    Ok(Material {
        fingerprint: Sha256Hex::from_digest(&digest),
        chain,
        key,
    })
}

/// TLS 1.3 only; ALPN `h2`, `http/1.1`; client certificates checked against the chain file's CA
/// certificates when the profile requires them (Internal Logic 1.4).
// spec: ordin-desktop/components/RemoteApi#SA-HTTP-01
pub(crate) fn server_config(
    material: &Material,
    client_certificate_required: bool,
) -> Result<Arc<ServerConfig>, RemoteApiError> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| RemoteApiError::TlsMaterialInvalid)?;
    let builder = if client_certificate_required {
        let mut roots = RootCertStore::empty();
        for ca in material.chain.iter().skip(1) {
            roots
                .add(ca.clone())
                .map_err(|_| RemoteApiError::TlsMaterialInvalid)?;
        }
        if roots.is_empty() {
            return Err(RemoteApiError::TlsMaterialInvalid);
        }
        let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .map_err(|_| RemoteApiError::TlsMaterialInvalid)?;
        builder.with_client_cert_verifier(verifier)
    } else {
        builder.with_no_client_auth()
    };
    let mut config = builder
        .with_single_cert(material.chain.clone(), material.key.clone_key())
        .map_err(|_| RemoteApiError::TlsMaterialInvalid)?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_addresses_are_loopback_rfc1918_and_rfc4193_only() {
        for ok in [
            "127.0.0.1",
            "10.20.4.17",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "::1",
            "fc00::1",
            "fd12:3456::1",
        ] {
            assert!(is_private(ok.parse().unwrap()), "{ok}");
        }
        for refused in [
            "203.0.113.7",
            "172.32.0.1",
            "8.8.8.8",
            "0.0.0.0",
            "2001:db8::1",
            "fe80::1",
        ] {
            assert!(!is_private(refused.parse().unwrap()), "{refused}");
        }
    }

    #[test]
    fn unreadable_material_is_refused() {
        assert_eq!(
            material("not a certificate", "not a key").err(),
            Some(RemoteApiError::TlsMaterialInvalid)
        );
    }
}
