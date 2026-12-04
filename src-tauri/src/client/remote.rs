use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crate::protocol::command::Command;
use crate::protocol::payload::{
    self, ClickAction, KeyEvent, KeyModifier, KeyText, MediaAction, MediaControl, MouseButton,
    MouseClick, MouseMove, MouseScroll, RemoteKey, VolumeAction, VolumeControl,
};

pub struct RemoteState {
    connection: Mutex<Option<RemoteConnection>>,
}

struct RemoteConnection {
    socket: UdpSocket,
    target: SocketAddr,
}

impl RemoteState {
    pub fn new() -> Self {
        Self {
            connection: Mutex::new(None),
        }
    }

    fn send_packet(&self, bytes: &[u8]) -> Result<(), String> {
        let guard = self.connection.lock().map_err(|_| "Remote lock poisoned")?;
        let conn = guard.as_ref().ok_or_else(|| "Not connected to a host".to_string())?;
        conn.socket
            .send_to(bytes, conn.target)
            .map(|_| ())
            .map_err(|e| format!("Failed to send UDP packet: {e}"))
    }

    fn send_encoded<T: Serialize>(&self, cmd: Command, payload: &T) -> Result<(), String> {
        let bytes = payload::encode_packet(cmd, payload)
            .map_err(|e| format!("Failed to encode payload: {e}"))?;
        self.send_packet(&bytes)
    }
}

#[tauri::command]
pub fn connect_host(
    address: String,
    port: u16,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    let ip: IpAddr = address
        .parse()
        .map_err(|e| format!("Invalid host address '{address}': {e}"))?;
    let bind_addr = if ip.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
    let socket =
        UdpSocket::bind(bind_addr).map_err(|e| format!("Failed to bind UDP socket: {e}"))?;

    let mut guard = state.connection.lock().map_err(|_| "Remote lock poisoned")?;
    *guard = Some(RemoteConnection {
        socket,
        target: SocketAddr::new(ip, port),
    });
    Ok(())
}

#[tauri::command]
pub fn disconnect_host(state: State<'_, RemoteState>) -> Result<(), String> {
    let mut guard = state.connection.lock().map_err(|_| "Remote lock poisoned")?;
    *guard = None;
    Ok(())
}

#[tauri::command]
pub fn send_mouse_move(dx: i32, dy: i32, state: State<'_, RemoteState>) -> Result<(), String> {
    state.send_encoded(Command::MouseMove, &MouseMove { dx, dy })
}

#[tauri::command]
pub fn send_mouse_click(
    button: u8,
    action: u8,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    let button = MouseButton::try_from(button).map_err(|b| format!("Unknown mouse button: {b}"))?;
    let action = ClickAction::try_from(action).map_err(|a| format!("Unknown click action: {a}"))?;
    state.send_encoded(Command::MouseClick, &MouseClick { button, action })
}

#[tauri::command]
pub fn send_mouse_scroll(
    amount: i32,
    axis: i32,
    state: State<'_, RemoteState>,
) -> Result<(), String> {
    state.send_encoded(Command::MouseScroll, &MouseScroll { amount, axis })
}

#[tauri::command]
pub fn send_volume(action: u8, state: State<'_, RemoteState>) -> Result<(), String> {
    let action =
        VolumeAction::try_from(action).map_err(|a| format!("Unknown volume action: {a}"))?;
    state.send_encoded(Command::Volume, &VolumeControl { action })
}

#[tauri::command]
pub fn send_media(action: u8, state: State<'_, RemoteState>) -> Result<(), String> {
    let action =
        MediaAction::try_from(action).map_err(|a| format!("Unknown media action: {a}"))?;
    state.send_encoded(Command::Media, &MediaControl { action })
}

#[tauri::command]
pub fn send_key_text(text: String, state: State<'_, RemoteState>) -> Result<(), String> {
    state.send_encoded(Command::KeyText, &KeyText { text })
}

#[tauri::command]
pub fn send_key_event(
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

    state.send_encoded(
        Command::KeyEvent,
        &KeyEvent {
            key,
            action: Some(action),
            modifiers: parsed_modifiers,
            char,
        },
    )
}

#[tauri::command]
pub fn send_shutdown(state: State<'_, RemoteState>) -> Result<(), String> {
    state.send_packet(&payload::encode_empty(Command::Shutdown))
}

#[tauri::command]
pub fn send_reboot(state: State<'_, RemoteState>) -> Result<(), String> {
    state.send_packet(&payload::encode_empty(Command::Reboot))
}
