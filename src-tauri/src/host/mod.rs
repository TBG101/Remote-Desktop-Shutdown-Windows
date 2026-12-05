use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::AppHandle;

use crate::host::transfer::history::DownloadHistoryStore;
use crate::identity::DeviceIdentity;
use crate::tls::{build_server_config, negotiated_alpn, ALPN_CONTROL, ALPN_H3};

pub mod commands;
#[cfg(desktop)]
pub mod control;
pub mod discovery;
pub mod network;
pub mod transfer;

pub fn start_host_daemon(
    download_dir: PathBuf,
    identity: DeviceIdentity,
    history: Arc<DownloadHistoryStore>,
    app_handle: AppHandle,
) {
    let hostname = match commands::hostname::get_hostname() {
        Ok(hostname) => hostname,
        Err(err) => {
            eprintln!("Failed to resolve hostname: {err}");
            return;
        }
    };

    let socket = match UdpSocket::bind(("0.0.0.0", discovery::advertise::COMMAND_PORT))
        .or_else(|_| UdpSocket::bind(("0.0.0.0", 0)))
    {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Failed to bind host QUIC UDP socket: {err}");
            return;
        }
    };

    if let Err(err) = socket.set_nonblocking(true) {
        eprintln!("Failed to set host QUIC socket nonblocking: {err}");
        return;
    }

    let quic_port = match socket.local_addr() {
        Ok(addr) => addr.port(),
        Err(err) => {
            eprintln!("Failed to read host QUIC socket address: {err}");
            return;
        }
    };

    let server_config = match build_server_config(&identity) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("Failed to build host QUIC TLS server config: {err}");
            return;
        }
    };

    if let Err(err) = discovery::advertise::advertise(&hostname, quic_port, &identity.fingerprint) {
        eprintln!("Failed to start mDNS advertisement: {err}");
    }

    tauri::async_runtime::spawn(async move {
        let endpoint = match quinn::Endpoint::new(
            quinn::EndpointConfig::default(),
            Some(server_config),
            socket,
            Arc::new(quinn::TokioRuntime),
        ) {
            Ok(ep) => ep,
            Err(err) => {
                eprintln!("Failed to start host QUIC endpoint: {err}");
                return;
            }
        };

        println!("QUIC mTLS host listening on 0.0.0.0:{quic_port}");

        let _ = std::fs::create_dir_all(&download_dir);
        let store = Arc::new(transfer::session::SessionStore::new());

        while let Some(incoming) = endpoint.accept().await {
            let store = Arc::clone(&store);
            let download_dir = download_dir.clone();
            let history = Arc::clone(&history);
            let app_handle = app_handle.clone();

            tokio::spawn(async move {
                let conn = match incoming.await {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("Incoming QUIC mTLS handshake failed: {err}");
                        return;
                    }
                };

                match negotiated_alpn(&conn).as_deref() {
                    Some(ALPN_H3) => {
                        transfer::server::handle_h3_connection(
                            conn,
                            store,
                            download_dir,
                            history,
                            Some(app_handle),
                        )
                        .await;
                    }
                    Some(ALPN_CONTROL) => {
                        network::server::handle_control_connection(conn).await;
                    }
                    other => {
                        eprintln!("Closing QUIC connection with unsupported ALPN: {other:?}");
                        conn.close(0u32.into(), b"unsupported alpn");
                    }
                }
            });
        }
    });
}
