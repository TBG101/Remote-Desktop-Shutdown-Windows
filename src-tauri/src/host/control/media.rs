use enigo::Keyboard;

use crate::{
    host::control::input::get_enigo,
    protocol::payload::{MediaAction, MediaControl},
};

pub fn control_media(playload: MediaControl) {
    let enigo = get_enigo();

    let action = match playload.action {
        MediaAction::NEXT => enigo::Key::MediaNextTrack,
        MediaAction::PREVIOUS => enigo::Key::MediaPrevTrack,
        MediaAction::PLAY => enigo::Key::MediaPlayPause,
        MediaAction::STOP => enigo::Key::MediaStop,
    };

    if let Err(err) = enigo
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .key(action, enigo::Direction::Click)
    {
        log::warn!("Failed to send media key {action:?}: {err}");
    }
}
