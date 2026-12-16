use std::fmt::{Debug, Display, Formatter};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::WebPkiClientVerifier;
use rustls::{
    CertificateError, DigitallySignedStruct, DistinguishedName, Error, OtherError, RootCertStore,
    SignatureScheme,
};

use crate::identity::{fingerprint_from_cert_der, DeviceIdentity};

pub const ALPN_H3: &[u8] = b"h3";
pub const ALPN_CONTROL: &[u8] = b"twinlink-ctrl";
pub const QUIC_SNI: &str = "twinlink";

#[allow(deprecated)]
fn ring_provider() -> Arc<CryptoProvider> {
    let provider = rustls::crypto::ring::default_provider();
    let _ = provider.clone().install_default();
    Arc::new(provider)
}

#[derive(Debug)]
struct RejectedCert(String);

impl Display for RejectedCert {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RejectedCert {}

fn rejected(reason: String) -> Error {
    Error::InvalidCertificate(CertificateError::Other(OtherError(Arc::new(RejectedCert(
        reason,
    )))))
}

fn parse_identity_credentials(
    identity: &DeviceIdentity,
) -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), String> {
    let cert = CertificateDer::from_pem_slice(identity.certificate_pem.as_bytes())
        .map_err(|e| format!("Invalid identity certificate PEM: {e}"))?;
    let key = PrivateKeyDer::from_pem_slice(identity.private_key_pem.as_bytes())
        .map_err(|e| format!("Invalid identity private key PEM: {e}"))?;
    Ok((cert, key))
}

fn build_dummy_root_store(cert: CertificateDer<'static>) -> Result<RootCertStore, String> {
    let mut store = RootCertStore::empty();
    store
        .add(cert)
        .map_err(|e| format!("Failed to add identity cert to root store: {e}"))?;
    Ok(store)
}

/// Verifies peer server certificates by SHA-256 fingerprint pinning (ignoring SNI/SANs).
struct PinnedServerCertVerifier {
    inner: Arc<dyn ServerCertVerifier>,
    expected_fingerprint: Option<String>,
}

impl PinnedServerCertVerifier {
    fn try_new(
        own_cert: CertificateDer<'static>,
        expected_fingerprint: Option<&str>,
    ) -> Result<Self, String> {
        let root_store = build_dummy_root_store(own_cert)?;
        let inner =
            WebPkiServerVerifier::builder_with_provider(Arc::new(root_store), ring_provider())
                .build()
                .map_err(|e| format!("Failed to build server verifier: {e}"))?;

        let expected = expected_fingerprint
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_uppercase);

        Ok(Self {
            inner,
            expected_fingerprint: expected,
        })
    }
}

impl Debug for PinnedServerCertVerifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedServerCertVerifier")
            .field("expected_fingerprint", &self.expected_fingerprint)
            .finish()
    }
}

impl ServerCertVerifier for PinnedServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if end_entity.as_ref().is_empty() {
            log::warn!("Server presented an empty TLS certificate");
            return Err(rejected(
                "Server presented an empty certificate".to_string(),
            ));
        }

        let actual = fingerprint_from_cert_der(end_entity.as_ref());
        if let Some(expected) = &self.expected_fingerprint {
            if &actual != expected {
                log::warn!(
                    "Server certificate fingerprint mismatch: expected={}, actual={}",
                    crate::logging::short_fp(expected),
                    crate::logging::short_fp(&actual)
                );
                return Err(rejected(format!(
                    "Server certificate fingerprint mismatch: expected {expected}, got {actual}"
                )));
            }
        }

        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

/// Requires and verifies client certificates during mTLS handshakes.
struct PeerClientCertVerifier {
    inner: Arc<dyn ClientCertVerifier>,
}

impl PeerClientCertVerifier {
    fn try_new(own_cert: CertificateDer<'static>) -> Result<Self, String> {
        let root_store = build_dummy_root_store(own_cert)?;
        let inner =
            WebPkiClientVerifier::builder_with_provider(Arc::new(root_store), ring_provider())
                .build()
                .map_err(|e| format!("Failed to build client verifier: {e}"))?;

        Ok(Self { inner })
    }
}

impl Debug for PeerClientCertVerifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeerClientCertVerifier").finish()
    }
}

impl ClientCertVerifier for PeerClientCertVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        self.inner.root_hint_subjects()
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        if end_entity.as_ref().is_empty() {
            log::warn!("Client presented an empty TLS certificate");
            return Err(rejected(
                "Client presented an empty certificate".to_string(),
            ));
        }
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn build_transport_config() -> quinn::TransportConfig {
    let mut transport = quinn::TransportConfig::default();
    transport.keep_alive_interval(Some(Duration::from_secs(5)));
    transport.max_idle_timeout(Some(
        quinn::IdleTimeout::try_from(Duration::from_secs(30)).expect("valid idle timeout"),
    ));
    transport.datagram_receive_buffer_size(Some(65536));
    transport.receive_window(quinn::VarInt::from_u32(16 * 1024 * 1024));
    transport.stream_receive_window(quinn::VarInt::from_u32(8 * 1024 * 1024));
    transport
}

pub fn build_server_config(identity: &DeviceIdentity) -> Result<quinn::ServerConfig, String> {
    let (cert, key) = parse_identity_credentials(identity)?;
    let verifier = PeerClientCertVerifier::try_new(cert.clone())?;

    let mut tls_config = rustls::ServerConfig::builder_with_provider(ring_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("Failed to set TLS 1.3 server protocol version: {e}"))?
        .with_client_cert_verifier(Arc::new(verifier))
        .with_single_cert(vec![cert], key)
        .map_err(|e| format!("Failed to configure server certificate: {e}"))?;

    tls_config.alpn_protocols = vec![ALPN_H3.to_vec(), ALPN_CONTROL.to_vec()];

    let quic_crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls_config)
        .map_err(|e| format!("Failed to create QUIC server crypto config: {e}"))?;
    let mut server_config = quinn::ServerConfig::with_crypto(Arc::new(quic_crypto));
    server_config.transport_config(Arc::new(build_transport_config()));

    Ok(server_config)
}

pub fn build_client_config(
    identity: &DeviceIdentity,
    expected_fingerprint: Option<&str>,
    alpn: &[u8],
) -> Result<quinn::ClientConfig, String> {
    let (cert, key) = parse_identity_credentials(identity)?;
    let verifier = PinnedServerCertVerifier::try_new(cert.clone(), expected_fingerprint)?;

    let mut tls_config = rustls::ClientConfig::builder_with_provider(ring_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("Failed to set TLS 1.3 client protocol version: {e}"))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_client_auth_cert(vec![cert], key)
        .map_err(|e| format!("Failed to configure client certificate: {e}"))?;

    tls_config.alpn_protocols = vec![alpn.to_vec()];

    let quic_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(tls_config)
        .map_err(|e| format!("Failed to create QUIC client crypto config: {e}"))?;
    let mut client_config = quinn::ClientConfig::new(Arc::new(quic_crypto));
    client_config.transport_config(Arc::new(build_transport_config()));

    Ok(client_config)
}

pub fn negotiated_alpn(conn: &quinn::Connection) -> Option<Vec<u8>> {
    conn.handshake_data()?
        .downcast::<quinn::crypto::rustls::HandshakeData>()
        .ok()?
        .protocol
}

#[allow(dead_code)]
pub fn peer_fingerprint(conn: &quinn::Connection) -> Option<String> {
    let certs = conn
        .peer_identity()?
        .downcast::<Vec<CertificateDer<'static>>>()
        .ok()?;
    certs.first().map(|c| fingerprint_from_cert_der(c.as_ref()))
}

pub async fn connect_quic(
    ip: IpAddr,
    port: u16,
    identity: &DeviceIdentity,
    expected_fingerprint: Option<&str>,
    alpn: &[u8],
) -> Result<(quinn::Endpoint, quinn::Connection), String> {
    let bind_addr = if ip.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
    let socket = UdpSocket::bind(bind_addr)
        .map_err(|e| format!("Failed to bind client QUIC UDP socket: {e}"))?;
    socket
        .set_nonblocking(true)
        .map_err(|e| format!("Failed to set client UDP socket nonblocking: {e}"))?;

    let client_config = build_client_config(identity, expected_fingerprint, alpn)?;
    let endpoint = quinn::Endpoint::new(
        quinn::EndpointConfig::default(),
        None,
        socket,
        Arc::new(quinn::TokioRuntime),
    )
    .map_err(|e| format!("Failed to create client QUIC endpoint: {e}"))?;

    let target = SocketAddr::new(ip, port);
    let alpn_str = String::from_utf8_lossy(alpn);
    log::debug!(
        "Initiating QUIC mTLS connection to {target} (alpn={alpn_str}, expected_fp={})",
        expected_fingerprint
            .map(crate::logging::short_fp)
            .unwrap_or_else(|| "any".to_string())
    );
    let connecting = endpoint
        .connect_with(client_config, target, QUIC_SNI)
        .map_err(|e| format!("Failed to initiate QUIC connection to {target}: {e}"))?;

    let conn = connecting.await.map_err(|e| {
        log::warn!("QUIC mTLS handshake failed with {target} (alpn={alpn_str}): {e}");
        format!("QUIC mTLS handshake failed with {target}: {e}")
    })?;

    log::debug!("QUIC mTLS connected to {target} (alpn={alpn_str})");
    Ok((endpoint, conn))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::generate_identity;

    fn spawn_test_server(
        server_identity: &DeviceIdentity,
    ) -> (
        u16,
        quinn::Endpoint,
        tokio::sync::oneshot::Receiver<(Option<Vec<u8>>, Option<String>)>,
    ) {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server_config = build_server_config(server_identity).unwrap();
        let endpoint = quinn::Endpoint::new(
            quinn::EndpointConfig::default(),
            Some(server_config),
            socket,
            Arc::new(quinn::TokioRuntime),
        )
        .unwrap();

        let (tx, rx) = tokio::sync::oneshot::channel();
        let server_endpoint = endpoint.clone();
        tokio::spawn(async move {
            if let Some(incoming) = server_endpoint.accept().await {
                if let Ok(conn) = incoming.await {
                    let _ = tx.send((negotiated_alpn(&conn), peer_fingerprint(&conn)));
                    conn.closed().await;
                }
            }
        });

        (port, endpoint, rx)
    }

    #[tokio::test]
    async fn mtls_handshake_succeeds_and_extracts_peer_fingerprint() {
        let server_id = generate_identity().unwrap();
        let client_id = generate_identity().unwrap();
        let (port, server_ep, server_rx) = spawn_test_server(&server_id);

        let (client_ep, client_conn) = connect_quic(
            IpAddr::from([127, 0, 0, 1]),
            port,
            &client_id,
            Some(&server_id.fingerprint),
            ALPN_CONTROL,
        )
        .await
        .expect("mTLS handshake should succeed");

        assert_eq!(negotiated_alpn(&client_conn).as_deref(), Some(ALPN_CONTROL));
        assert_eq!(
            peer_fingerprint(&client_conn).as_deref(),
            Some(server_id.fingerprint.as_str())
        );

        let (server_alpn, server_peer_fp) = server_rx.await.unwrap();
        assert_eq!(server_alpn.as_deref(), Some(ALPN_CONTROL));
        assert_eq!(
            server_peer_fp.as_deref(),
            Some(client_id.fingerprint.as_str())
        );

        client_conn.close(0u32.into(), b"done");
        client_ep.wait_idle().await;
        server_ep.close(0u32.into(), b"done");
    }

    #[tokio::test]
    async fn mtls_handshake_rejects_mismatched_fingerprint() {
        let server_id = generate_identity().unwrap();
        let client_id = generate_identity().unwrap();
        let (port, server_ep, _server_rx) = spawn_test_server(&server_id);

        let wrong_fp = "0".repeat(64);
        let result = connect_quic(
            IpAddr::from([127, 0, 0, 1]),
            port,
            &client_id,
            Some(&wrong_fp),
            ALPN_H3,
        )
        .await;

        assert!(
            result.is_err(),
            "expected handshake to reject wrong fingerprint"
        );
        server_ep.close(0u32.into(), b"done");
    }
}
