use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tauri::AppHandle;

use crate::host::transfer::history::DownloadHistoryStore;
use crate::identity::DeviceIdentity;
use crate::settings::{AppSettings, SettingsStore};
use crate::tls::{build_server_config, negotiated_alpn, ALPN_CONTROL, ALPN_H3};

pub mod commands;
#[cfg(desktop)]
pub mod control;
pub mod discovery;
pub mod network;
pub mod transfer;

static HOST_QUIC_PORT: OnceLock<u16> = OnceLock::new();

pub fn default_device_name() -> String {
    let base = commands::hostname::get_hostname()
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Remote Control".to_string());

    if crate::is_dev_build() {
        format!("{base} (Dev)")
    } else {
        base
    }
}

pub fn effective_device_name(settings: &AppSettings) -> String {
    settings
        .device_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(default_device_name)
}

pub fn sync_advertisement(settings: &AppSettings, fingerprint: &str) {
    let Some(&quic_port) = HOST_QUIC_PORT.get() else {
        return;
    };

    if !settings.discoverable {
        discovery::advertise::stop();
        return;
    }

    let name = effective_device_name(settings);
    if let Err(err) = discovery::advertise::start_or_update(&name, quic_port, fingerprint) {
        eprintln!("Failed to update mDNS advertisement: {err}");
    }
}

pub fn start_host_daemon(
    default_download_dir: PathBuf,
    identity: DeviceIdentity,
    history: Arc<DownloadHistoryStore>,
    settings: Arc<SettingsStore>,
    app_handle: AppHandle,
) {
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

    let _ = HOST_QUIC_PORT.set(quic_port);

    let server_config = match build_server_config(&identity) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("Failed to build host QUIC TLS server config: {err}");
            return;
        }
    };

    let initial_settings = settings.get();
    sync_advertisement(&initial_settings, &identity.fingerprint);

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

        let store = Arc::new(transfer::session::SessionStore::new());

        while let Some(incoming) = endpoint.accept().await {
            if !settings.get().discoverable {
                incoming.refuse();
                continue;
            }

            let store = Arc::clone(&store);
            let default_download_dir = default_download_dir.clone();
            let history = Arc::clone(&history);
            let settings = Arc::clone(&settings);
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
                            default_download_dir,
                            history,
                            settings,
                            Some(app_handle),
                        )
                        .await;
                    }
                    Some(ALPN_CONTROL) => {
                        network::server::handle_control_connection(conn, settings).await;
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
