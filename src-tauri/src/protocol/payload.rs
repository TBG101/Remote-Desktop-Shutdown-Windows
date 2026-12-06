use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io;

use crate::protocol::command::Command;

// ==========================================
// MOUSE MOVEMENT DATA STRUCTURE
// ==========================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseMove {
    pub dx: i32,
    pub dy: i32,
}

// ==========================================
// MOUSE BUTTON DEFINITIONS & CONVERSIONS
// ==========================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(into = "u8", try_from = "u8")]
pub enum MouseButton {
    Left = 0x00,
    Right = 0x01,
    Middle = 0x02,
}

impl MouseButton {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl From<MouseButton> for u8 {
    fn from(value: MouseButton) -> Self {
        value as u8
    }
}

impl TryFrom<u8> for MouseButton {
    type Error = u8;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        match byte {
            0x00 => Ok(Self::Left),
            0x01 => Ok(Self::Right),
            0x02 => Ok(Self::Middle),
            other => Err(other),
        }
    }
}

// ==========================================
// CLICK ACTION DEFINITIONS & CONVERSIONS
// ==========================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(into = "u8", try_from = "u8")]
pub enum ClickAction {
    Click = 0x00,
    Press = 0x01,
    Release = 0x02,
}

impl From<ClickAction> for u8 {
    fn from(value: ClickAction) -> Self {
        value as u8
    }
}

impl TryFrom<u8> for ClickAction {
    type Error = u8;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        match byte {
            0x00 => Ok(Self::Click),
            0x01 => Ok(Self::Press),
            0x02 => Ok(Self::Release),
            other => Err(other),
        }
    }
}

// ==========================================
// MOUSE CLICK & SCROLL STRUCTURES
// ==========================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseClick {
    pub button: MouseButton,
    pub action: ClickAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseScroll {
    pub amount: i32,
    pub axis: i32, // 1 means vertical, 0 means horizontal
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseZoom {
    pub delta: i32, // > 0 zoom in, < 0 zoom out
}

// ==========================================
// VOLUME ACTION DEFINITIONS & CONVERSIONS
// ==========================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(into = "u8", try_from = "u8")]
pub enum VolumeAction {
    Mute = 0x00,
    Down = 0x01,
    Up = 0x02,
}

impl From<VolumeAction> for u8 {
    fn from(value: VolumeAction) -> Self {
        match value {
            VolumeAction::Mute => 0x00,
            VolumeAction::Down => 0x01,
            VolumeAction::Up => 0x02,
        }
    }
}

impl TryFrom<u8> for VolumeAction {
    type Error = u8;
    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        match byte {
            0x00 => Ok(Self::Mute),
            0x01 => Ok(Self::Down),
            0x02 => Ok(Self::Up),
            other => Err(other),
        }
    }
}

// ==========================================
// VOLUME CONTROL DATA STRUCTURE
// ==========================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeControl {
    pub action: VolumeAction,
}

// ==========================================
// MEDIA ACTION DEFINITIONS & CONVERSIONS
// ==========================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(into = "u8", try_from = "u8")]
pub enum MediaAction {
    STOP = 0x00,
    PLAY = 0x01,
    NEXT = 0x02,
    PREVIOUS = 0x03,
}

impl From<MediaAction> for u8 {
    fn from(value: MediaAction) -> Self {
        match value {
            MediaAction::STOP => 0x00,
            MediaAction::PLAY => 0x01,
            MediaAction::NEXT => 0x02,
            MediaAction::PREVIOUS => 0x03,
        }
    }
}

impl TryFrom<u8> for MediaAction {
    type Error = u8;
    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        match byte {
            0x00 => Ok(Self::STOP),
            0x01 => Ok(Self::PLAY),
            0x02 => Ok(Self::NEXT),
            0x03 => Ok(Self::PREVIOUS),
            other => Err(other),
        }
    }
}

// ==========================================
// MEDIA CONTROL DATA STRUCTURE
// ==========================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaControl {
    pub action: MediaAction,
}

// ==========================================
// KEYBOARD DATA STRUCTURES
// ==========================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyText {
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(into = "u8", try_from = "u8")]
pub enum KeyModifier {
    Ctrl = 0x00,
    Alt = 0x01,
    Shift = 0x02,
    Meta = 0x03,
}

impl From<KeyModifier> for u8 {
    fn from(value: KeyModifier) -> Self {
        value as u8
    }
}

impl TryFrom<u8> for KeyModifier {
    type Error = u8;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        match byte {
            0x00 => Ok(Self::Ctrl),
            0x01 => Ok(Self::Alt),
            0x02 => Ok(Self::Shift),
            0x03 => Ok(Self::Meta),
            other => Err(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(into = "u8", try_from = "u8")]
pub enum RemoteKey {
    Backspace = 0x00,
    Return = 0x01,
    Escape = 0x02,
    Tab = 0x03,
    Delete = 0x04,
    Space = 0x05,
    Left = 0x06,
    Right = 0x07,
    Up = 0x08,
    Down = 0x09,
    Home = 0x0A,
    End = 0x0B,
    PageUp = 0x0C,
    PageDown = 0x0D,
    CapsLock = 0x0E,
    F1 = 0x10,
    F2 = 0x11,
    F3 = 0x12,
    F4 = 0x13,
    F5 = 0x14,
    F6 = 0x15,
    F7 = 0x16,
    F8 = 0x17,
    F9 = 0x18,
    F10 = 0x19,
    F11 = 0x1A,
    F12 = 0x1B,
    Meta = 0x20,
    Control = 0x21,
    Alt = 0x22,
    Shift = 0x23,
    Char = 0xFE,
}

impl From<RemoteKey> for u8 {
    fn from(value: RemoteKey) -> Self {
        value as u8
    }
}

impl TryFrom<u8> for RemoteKey {
    type Error = u8;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        match byte {
            0x00 => Ok(Self::Backspace),
            0x01 => Ok(Self::Return),
            0x02 => Ok(Self::Escape),
            0x03 => Ok(Self::Tab),
            0x04 => Ok(Self::Delete),
            0x05 => Ok(Self::Space),
            0x06 => Ok(Self::Left),
            0x07 => Ok(Self::Right),
            0x08 => Ok(Self::Up),
            0x09 => Ok(Self::Down),
            0x0A => Ok(Self::Home),
            0x0B => Ok(Self::End),
            0x0C => Ok(Self::PageUp),
            0x0D => Ok(Self::PageDown),
            0x0E => Ok(Self::CapsLock),
            0x10 => Ok(Self::F1),
            0x11 => Ok(Self::F2),
            0x12 => Ok(Self::F3),
            0x13 => Ok(Self::F4),
            0x14 => Ok(Self::F5),
            0x15 => Ok(Self::F6),
            0x16 => Ok(Self::F7),
            0x17 => Ok(Self::F8),
            0x18 => Ok(Self::F9),
            0x19 => Ok(Self::F10),
            0x1A => Ok(Self::F11),
            0x1B => Ok(Self::F12),
            0x20 => Ok(Self::Meta),
            0x21 => Ok(Self::Control),
            0x22 => Ok(Self::Alt),
            0x23 => Ok(Self::Shift),
            0xFE => Ok(Self::Char),
            other => Err(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyEvent {
    pub key: RemoteKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ClickAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<KeyModifier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub char: Option<String>,
}

// ==========================================
// PAYLOAD ENCODING & DECODING UTILITIES
// ==========================================

/// Decodes a serialized binary payload into any type implementing `DeserializeOwned`.
#[cfg_attr(not(desktop), allow(dead_code))]
pub fn decode<T: DeserializeOwned>(payload: &[u8]) -> io::Result<T> {
    rmp_serde::from_slice(payload).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Encodes a command ID and MessagePack-named map payload into a UDP packet.
pub fn encode_packet<T: Serialize>(cmd: Command, payload: &T) -> io::Result<Vec<u8>> {
    let encoded = rmp_serde::to_vec_named(payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let mut packet = Vec::with_capacity(1 + encoded.len());
    packet.push(cmd as u8);
    packet.extend_from_slice(&encoded);
    Ok(packet)
}

/// Encodes a command with an empty MessagePack map (matching Flutter's `Protocol.encode(cmd)`).
pub fn encode_empty(cmd: Command) -> Vec<u8> {
    vec![cmd as u8, 0x80]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_mouse_packets() {
        let mv = MouseMove { dx: -12, dy: 34 };
        let bytes = encode_packet(Command::MouseMove, &mv).unwrap();
        assert_eq!(bytes[0], Command::MouseMove as u8);
        assert_eq!(decode::<MouseMove>(&bytes[1..]).unwrap(), mv);

        let click = MouseClick {
            button: MouseButton::Right,
            action: ClickAction::Press,
        };
        let bytes = encode_packet(Command::MouseClick, &click).unwrap();
        assert_eq!(bytes[0], Command::MouseClick as u8);
        assert_eq!(decode::<MouseClick>(&bytes[1..]).unwrap(), click);

        let scroll = MouseScroll {
            amount: -3,
            axis: 1,
        };
        let bytes = encode_packet(Command::MouseScroll, &scroll).unwrap();
        assert_eq!(bytes[0], Command::MouseScroll as u8);
        assert_eq!(decode::<MouseScroll>(&bytes[1..]).unwrap(), scroll);

        for zoom in [MouseZoom { delta: 2 }, MouseZoom { delta: -3 }] {
            let bytes = encode_packet(Command::MouseZoom, &zoom).unwrap();
            assert_eq!(bytes[0], Command::MouseZoom as u8);
            assert_eq!(decode::<MouseZoom>(&bytes[1..]).unwrap(), zoom);
        }
    }

    #[test]
    fn roundtrips_volume_and_media_variants() {
        for action in [VolumeAction::Mute, VolumeAction::Down, VolumeAction::Up] {
            let payload = VolumeControl { action };
            let bytes = encode_packet(Command::Volume, &payload).unwrap();
            assert_eq!(bytes[0], Command::Volume as u8);
            assert_eq!(decode::<VolumeControl>(&bytes[1..]).unwrap(), payload);
        }

        for action in [
            MediaAction::STOP,
            MediaAction::PLAY,
            MediaAction::NEXT,
            MediaAction::PREVIOUS,
        ] {
            let payload = MediaControl { action };
            let bytes = encode_packet(Command::Media, &payload).unwrap();
            assert_eq!(bytes[0], Command::Media as u8);
            assert_eq!(decode::<MediaControl>(&bytes[1..]).unwrap(), payload);
        }
    }

    #[test]
    fn roundtrips_keyboard_packets() {
        let kt = KeyText {
            text: "hello world".to_string(),
        };
        let bytes = encode_packet(Command::KeyText, &kt).unwrap();
        assert_eq!(bytes[0], Command::KeyText as u8);
        assert_eq!(decode::<KeyText>(&bytes[1..]).unwrap(), kt);

        let ke = KeyEvent {
            key: RemoteKey::Char,
            action: Some(ClickAction::Click),
            modifiers: vec![KeyModifier::Ctrl, KeyModifier::Shift],
            char: Some("a".to_string()),
        };
        let bytes = encode_packet(Command::KeyEvent, &ke).unwrap();
        assert_eq!(bytes[0], Command::KeyEvent as u8);
        assert_eq!(decode::<KeyEvent>(&bytes[1..]).unwrap(), ke);
    }

    #[test]
    fn encodes_empty_command() {
        let bytes = encode_empty(Command::Shutdown);
        assert_eq!(bytes, vec![Command::Shutdown as u8, 0x80]);
    }
}
