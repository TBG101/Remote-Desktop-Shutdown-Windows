use std::sync::Arc;

use crate::host::network::protocol;
use crate::settings::SettingsStore;

const MAX_CONTROL_STREAM_BYTES: usize = 64 * 1024;

pub async fn handle_control_connection(conn: quinn::Connection, settings: Arc<SettingsStore>) {
    let remote_addr = conn.remote_address();
    let peer_fp = crate::tls::peer_fingerprint(&conn)
        .map(|fp| crate::logging::short_fp(&fp))
        .unwrap_or_else(|| "none".to_string());
    log::info!("Control peer connected: {remote_addr} (fp={peer_fp})");

    let datagram_conn = conn.clone();
    let datagram_settings = Arc::clone(&settings);
    let datagram_task = tokio::spawn(async move {
        loop {
            match datagram_conn.read_datagram().await {
                Ok(datagram) => {
                    if let Err(err) = protocol::handle_command(&datagram, &datagram_settings) {
                        log::warn!("Control datagram command failed from {remote_addr}: {err}");
                    }
                }
                Err(quinn::ConnectionError::ApplicationClosed(_))
                | Err(quinn::ConnectionError::LocallyClosed) => break,
                Err(err) => {
                    log::debug!("Control datagram loop ended for {remote_addr}: {err}");
                    break;
                }
            }
        }
    });

    loop {
        match conn.accept_uni().await {
            Ok(mut recv) => {
                let stream_settings = Arc::clone(&settings);
                tokio::spawn(async move {
                    match recv.read_to_end(MAX_CONTROL_STREAM_BYTES).await {
                        Ok(bytes) => {
                            if let Err(err) = protocol::handle_command(&bytes, &stream_settings) {
                                log::warn!(
                                    "Control stream command failed from {remote_addr}: {err}"
                                );
                            }
                        }
                        Err(err) => {
                            log::warn!("Failed reading control stream from {remote_addr}: {err}");
                        }
                    }
                });
            }
            Err(quinn::ConnectionError::ApplicationClosed(frame)) => {
                let reason = String::from_utf8_lossy(&frame.reason);
                log::info!(
                    "Control peer disconnected: {remote_addr} (fp={peer_fp}, reason={reason})"
                );
                break;
            }
            Err(quinn::ConnectionError::LocallyClosed) => {
                log::info!("Control connection closed locally: {remote_addr} (fp={peer_fp})");
                break;
            }
            Err(err) => {
                log::warn!("Control connection ended for {remote_addr} (fp={peer_fp}): {err}");
                break;
            }
        }
    }

    datagram_task.abort();
}
