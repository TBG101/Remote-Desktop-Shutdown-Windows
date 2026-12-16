use enigo::Keyboard;

use crate::{
    host::control::input::get_enigo,
    protocol::payload::{VolumeAction, VolumeControl},
};

pub fn control_volume(payload: VolumeControl) {
    let enigo = get_enigo();

    let action = match payload.action {
        VolumeAction::Up => enigo::Key::VolumeUp,
        VolumeAction::Down => enigo::Key::VolumeDown,
        VolumeAction::Mute => enigo::Key::VolumeMute,
    };

    if let Err(err) = enigo
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .key(action, enigo::Direction::Click)
    {
        log::warn!("Failed to send volume key {action:?}: {err}");
    }
}
