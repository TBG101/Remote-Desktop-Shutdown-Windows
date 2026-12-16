use std::net::IpAddr;

use bytes::Bytes;
use serde::Serialize;
use tauri::State;
use tokio::sync::Mutex;

use crate::identity::IdentityState;
use crate::protocol::command::Command;
use crate::protocol::payload::{
    self, ClickAction, KeyEvent, KeyModifier, KeyText, MediaAction, MediaControl, MouseButton,
    MouseClick, MouseMove, MouseScroll, MouseZoom, RemoteKey, VolumeAction, VolumeControl,
};
use crate::tls::{connect_quic, ALPN_CONTROL};

pub struct RemoteState {
    connection: Mutex<Option<RemoteConnection>>,
}

struct RemoteConnection {
    _endpoint: quinn::Endpoint,
    conn: quinn::Connection,
}

impl RemoteState {
    pub fn new() -> Self {
        Self {
            connection: Mutex::new(None),
        }
    }

    async fn current_connection(&self) -> Result<quinn::Connection, String> {
        let guard = self.connection.lock().await;
        guard
            .as_ref()
            .map(|c| c.conn.clone())
            .ok_or_else(|| "Not connected to a host".to_string())
    }

    async fn send_datagram(&self, bytes: Vec<u8>) -> Result<(), String> {
        let conn = self.current_connection().await?;
        conn.send_datagram(Bytes::from(bytes))
            .map_err(|e| format!("Failed to send QUIC datagram: {e}"))
    }

    async fn send_reliable(&self, bytes: Vec<u8>) -> Result<(), String> {
        let conn = self.current_connection().await?;
        let mut stream = conn
            .open_uni()
            .await
            .map_err(|e| format!("Failed to open QUIC control stream: {e}"))?;
        stream
            .write_all(&bytes)
            .await
            .map_err(|e| format!("Failed to write QUIC control command: {e}"))?;
        stream
            .finish()
            .map_err(|e| format!("Failed to finish QUIC control stream: {e}"))?;
        Ok(())
    }

    fn encode<T: Serialize>(cmd: Command, payload: &T) -> Result<Vec<u8>, String> {
        payload::encode_packet(cmd, payload).map_err(|e| format!("Failed to encode payload: {e}"))
    }
}

#[tauri::command]
pub async fn connect_host(
    address: String,
    port: u16,
    fingerprint: Option<String>,
    state: State<'_, RemoteState>,
    identity: State<'_, IdentityState>,
) -> Result<(), String> {
    let ip: IpAddr = address
        .parse()
        .map_err(|e| format!("Invalid host address '{address}': {e}"))?;

    let fp_short = fingerprint
        .as_deref()
        .map(crate::logging::short_fp)
        .unwrap_or_else(|| "none".to_string());

    let (endpoint, conn) = match connect_quic(
        ip,
        port,
        identity.identity(),
        fingerprint.as_deref(),
        ALPN_CONTROL,
    )
    .await
    {
        Ok(pair) => pair,
        Err(err) => {
            log::warn!("Failed to connect control session to {ip}:{port} (fp={fp_short}): {err}");
            return Err(err);
        }
    };

    let mut guard = state.connection.lock().await;
    if let Some(prev) = guard.take() {
        log::debug!(
            "Closing previous control session ({}) before reconnecting",
            prev.conn.remote_address()
        );
        prev.conn.close(0u32.into(), b"reconnect");
    }
    *guard = Some(RemoteConnection {
        _endpoint: endpoint,
        conn,
    });
    log::info!("Connected control session to {ip}:{port} (fp={fp_short})");
    Ok(())
}

#[tauri::command]
pub async fn disconnect_host(state: State<'_, RemoteState>) -> Result<(), String> {
    let mut guard = state.connection.lock().await;
    if let Some(prev) = guard.take() {
        log::info!(
            "Disconnecting control session from {}",
            prev.conn.remote_address()
        );
        prev.conn.close(0u32.into(), b"disconnect");
    }
    Ok(())
}

#[tauri::command]
pub async fn send_mouse_move(
    dx: i32,
    dy: i32,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    let bytes = RemoteState::encode(Command::MouseMove, &MouseMove { dx, dy })?;
    state.send_datagram(bytes).await
}

#[tauri::command]
pub async fn send_mouse_click(
    button: u8,
    action: u8,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    let button = MouseButton::try_from(button).map_err(|b| format!("Unknown mouse button: {b}"))?;
    let action = ClickAction::try_from(action).map_err(|a| format!("Unknown click action: {a}"))?;
    let bytes = RemoteState::encode(Command::MouseClick, &MouseClick { button, action })?;
    state.send_reliable(bytes).await
}

#[tauri::command]
pub async fn send_mouse_scroll(
    amount: i32,
    axis: i32,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    let bytes = RemoteState::encode(Command::MouseScroll, &MouseScroll { amount, axis })?;
    state.send_datagram(bytes).await
}

#[tauri::command]
pub async fn send_mouse_zoom(delta: i32, state: State<'_, RemoteState>) -> Result<(), String> {
    let bytes = RemoteState::encode(Command::MouseZoom, &MouseZoom { delta })?;
    state.send_datagram(bytes).await
}

#[tauri::command]
pub async fn send_volume(action: u8, state: State<'_, RemoteState>) -> Result<(), String> {
    let action =
        VolumeAction::try_from(action).map_err(|a| format!("Unknown volume action: {a}"))?;
    let bytes = RemoteState::encode(Command::Volume, &VolumeControl { action })?;
    state.send_reliable(bytes).await
}

#[tauri::command]
pub async fn send_media(action: u8, state: State<'_, RemoteState>) -> Result<(), String> {
    let action = MediaAction::try_from(action).map_err(|a| format!("Unknown media action: {a}"))?;
    let bytes = RemoteState::encode(Command::Media, &MediaControl { action })?;
    state.send_reliable(bytes).await
}

#[tauri::command]
pub async fn send_key_text(text: String, state: State<'_, RemoteState>) -> Result<(), String> {
    let bytes = RemoteState::encode(Command::KeyText, &KeyText { text })?;
    state.send_reliable(bytes).await
}

#[tauri::command]
pub async fn send_key_event(
    key: u8,
    action: u8,
    modifiers: Vec<u8>,
    char: Option<String>,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    let key = RemoteKey::try_from(key).map_err(|k| format!("Unknown remote key: {k}"))?;
    let action = ClickAction::try_from(action).map_err(|a| format!("Unknown click action: {a}"))?;
    let parsed_modifiers = modifiers
        .into_iter()
        .map(|m| KeyModifier::try_from(m).map_err(|bad| format!("Unknown key modifier: {bad}")))
        .collect::<Result<Vec<_>, _>>()?;

    let bytes = RemoteState::encode(
        Command::KeyEvent,
        &KeyEvent {
            key,
            action: Some(action),
            modifiers: parsed_modifiers,
            char,
        },
    )?;
    state.send_reliable(bytes).await
}

#[tauri::command]
pub async fn send_shutdown(state: State<'_, RemoteState>) -> Result<(), String> {
    log::info!("Sending remote shutdown command");
    state
        .send_reliable(payload::encode_empty(Command::Shutdown))
        .await
}

#[tauri::command]
pub async fn send_reboot(state: State<'_, RemoteState>) -> Result<(), String> {
    log::info!("Sending remote reboot command");
    state
        .send_reliable(payload::encode_empty(Command::Reboot))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::generate_identity;
    use crate::tls::build_server_config;
    use std::net::UdpSocket;
    use std::sync::Arc;

    #[tokio::test]
    async fn control_datagram_and_uni_stream_roundtrip_over_mtls_quic() {
        let server_id = generate_identity().unwrap();
        let client_id = generate_identity().unwrap();

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server_config = build_server_config(&server_id).unwrap();
        let server_ep = quinn::Endpoint::new(
            quinn::EndpointConfig::default(),
            Some(server_config),
            socket,
            Arc::new(quinn::TokioRuntime),
        )
        .unwrap();

        let (dg_tx, dg_rx) = tokio::sync::oneshot::channel();
        let (uni_tx, uni_rx) = tokio::sync::oneshot::channel();
        let accept_ep = server_ep.clone();
        tokio::spawn(async move {
            if let Some(incoming) = accept_ep.accept().await {
                if let Ok(conn) = incoming.await {
                    let dg = conn.read_datagram().await.unwrap();
                    let _ = dg_tx.send(dg.to_vec());

                    let mut recv = conn.accept_uni().await.unwrap();
                    let uni = recv.read_to_end(64 * 1024).await.unwrap();
                    let _ = uni_tx.send(uni);
                }
            }
        });

        let (client_ep, client_conn) = connect_quic(
            IpAddr::from([127, 0, 0, 1]),
            port,
            &client_id,
            Some(&server_id.fingerprint),
            ALPN_CONTROL,
        )
        .await
        .unwrap();

        let remote_state = RemoteState::new();
        {
            let mut guard = remote_state.connection.lock().await;
            *guard = Some(RemoteConnection {
                _endpoint: client_ep,
                conn: client_conn,
            });
        }

        let move_pkt =
            RemoteState::encode(Command::MouseMove, &MouseMove { dx: 12, dy: -7 }).unwrap();
        remote_state.send_datagram(move_pkt.clone()).await.unwrap();
        assert_eq!(dg_rx.await.unwrap(), move_pkt);

        let key_pkt = RemoteState::encode(
            Command::KeyText,
            &KeyText {
                text: "hello".to_string(),
            },
        )
        .unwrap();
        remote_state.send_reliable(key_pkt.clone()).await.unwrap();
        assert_eq!(uni_rx.await.unwrap(), key_pkt);

        let mut guard = remote_state.connection.lock().await;
        if let Some(c) = guard.take() {
            c.conn.close(0u32.into(), b"done");
        }
        server_ep.close(0u32.into(), b"done");
    }
}
