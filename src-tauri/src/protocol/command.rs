#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Shutdown = 0x01,
    ShutdownAll = 0x02,
    MouseMove = 0x03,
    MouseClick = 0x04,
    MouseScroll = 0x05,
    Volume = 0x06,
    Media = 0x07,
    Reboot = 0x08,
    KeyText = 0x09,
    KeyEvent = 0x0A,
    MouseZoom = 0x0B,
}

impl TryFrom<u8> for Command {
    type Error = u8;

    fn try_from(id: u8) -> Result<Self, Self::Error> {
        match id {
            0x01 => Ok(Command::Shutdown),
            0x02 => Ok(Command::ShutdownAll),
            0x03 => Ok(Command::MouseMove),
            0x04 => Ok(Command::MouseClick),
            0x05 => Ok(Command::MouseScroll),
            0x06 => Ok(Command::Volume),
            0x07 => Ok(Command::Media),
            0x08 => Ok(Command::Reboot),
            0x09 => Ok(Command::KeyText),
            0x0A => Ok(Command::KeyEvent),
            0x0B => Ok(Command::MouseZoom),
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn parses_reboot_command() {
        assert_eq!(Command::try_from(0x08), Ok(Command::Reboot));
    }

    #[test]
    fn parses_keyboard_commands() {
        assert_eq!(Command::try_from(0x09), Ok(Command::KeyText));
        assert_eq!(Command::try_from(0x0A), Ok(Command::KeyEvent));
    }

    #[test]
    fn parses_mouse_zoom_command() {
        assert_eq!(Command::try_from(0x0B), Ok(Command::MouseZoom));
    }

    #[test]
    fn rejects_unknown_command() {
        assert_eq!(Command::try_from(0xFF), Err(0xFF));
    }
}
