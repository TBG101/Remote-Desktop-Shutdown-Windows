use enigo::{Direction, Key, Keyboard};

use crate::{
    host::control::input::get_enigo,
    protocol::payload::{ClickAction, KeyEvent, KeyModifier, KeyText, RemoteKey},
};

pub fn type_text(payload: KeyText) {
    if payload.text.is_empty() {
        return;
    }

    let mut enigo = get_enigo().lock().unwrap_or_else(|e| e.into_inner());
    if let Err(err) = enigo.text(&payload.text) {
        log::warn!(
            "Failed to type remote text (len={}): {err}",
            payload.text.len()
        );
    }
}

pub fn send_key_event(payload: KeyEvent) {
    let Some(key) = to_enigo_key(payload.key, payload.char.as_deref()) else {
        log::debug!("Ignoring unmapped remote key: {:?}", payload.key);
        return;
    };

    let direction = match payload.action.unwrap_or(ClickAction::Click) {
        ClickAction::Click => Direction::Click,
        ClickAction::Press => Direction::Press,
        ClickAction::Release => Direction::Release,
    };

    let mut enigo = get_enigo().lock().unwrap_or_else(|e| e.into_inner());

    // NOTE (UDP trade-off): Commands arrive over connectionless UDP, which does
    // not guarantee delivery or ordering. Typing bursts can drop or reorder
    // packets under heavy loss, and separate Press/Release packets for
    // modifiers could leave a modifier stuck down if the Release packet is lost.
    // Wrapping modifiers atomically inside a single KeyEvent packet avoids
    // stuck modifier keys on Windows.
    if direction == Direction::Click && !payload.modifiers.is_empty() {
        for modifier in &payload.modifiers {
            if let Err(err) = enigo.key(modifier_to_enigo(*modifier), Direction::Press) {
                log::warn!("Failed to press modifier {modifier:?}: {err}");
            }
        }
        if let Err(err) = enigo.key(key, Direction::Click) {
            log::warn!("Failed to click modified key {:?}: {err}", payload.key);
        }
        for modifier in payload.modifiers.iter().rev() {
            if let Err(err) = enigo.key(modifier_to_enigo(*modifier), Direction::Release) {
                log::warn!("Failed to release modifier {modifier:?}: {err}");
            }
        }
        return;
    }

    if let Err(err) = enigo.key(key, direction) {
        log::warn!(
            "Failed to send key event {:?} ({direction:?}): {err}",
            payload.key
        );
    }
}

fn modifier_to_enigo(modifier: KeyModifier) -> Key {
    match modifier {
        KeyModifier::Ctrl => Key::Control,
        KeyModifier::Alt => Key::Alt,
        KeyModifier::Shift => Key::Shift,
        KeyModifier::Meta => Key::Meta,
    }
}

fn to_enigo_key(key: RemoteKey, ch: Option<&str>) -> Option<Key> {
    match key {
        RemoteKey::Backspace => Some(Key::Backspace),
        RemoteKey::Return => Some(Key::Return),
        RemoteKey::Escape => Some(Key::Escape),
        RemoteKey::Tab => Some(Key::Tab),
        RemoteKey::Delete => Some(Key::Delete),
        RemoteKey::Space => Some(Key::Space),
        RemoteKey::Left => Some(Key::LeftArrow),
        RemoteKey::Right => Some(Key::RightArrow),
        RemoteKey::Up => Some(Key::UpArrow),
        RemoteKey::Down => Some(Key::DownArrow),
        RemoteKey::Home => Some(Key::Home),
        RemoteKey::End => Some(Key::End),
        RemoteKey::PageUp => Some(Key::PageUp),
        RemoteKey::PageDown => Some(Key::PageDown),
        RemoteKey::CapsLock => Some(Key::CapsLock),
        RemoteKey::F1 => Some(Key::F1),
        RemoteKey::F2 => Some(Key::F2),
        RemoteKey::F3 => Some(Key::F3),
        RemoteKey::F4 => Some(Key::F4),
        RemoteKey::F5 => Some(Key::F5),
        RemoteKey::F6 => Some(Key::F6),
        RemoteKey::F7 => Some(Key::F7),
        RemoteKey::F8 => Some(Key::F8),
        RemoteKey::F9 => Some(Key::F9),
        RemoteKey::F10 => Some(Key::F10),
        RemoteKey::F11 => Some(Key::F11),
        RemoteKey::F12 => Some(Key::F12),
        RemoteKey::Meta => Some(Key::Meta),
        RemoteKey::Control => Some(Key::Control),
        RemoteKey::Alt => Some(Key::Alt),
        RemoteKey::Shift => Some(Key::Shift),
        RemoteKey::Char => ch.and_then(|s| s.chars().next()).map(Key::Unicode),
    }
}
