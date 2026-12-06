#[cfg(desktop)]
use crate::protocol::payload::{
    self, KeyEvent, KeyText, MediaControl, MouseClick, MouseMove, MouseScroll, MouseZoom,
    VolumeControl,
};
use std::io;

#[cfg(desktop)]
use crate::host::{commands, control};
use crate::protocol::command::Command;

pub fn handle_command(data: &[u8]) -> io::Result<()> {
    let Some((&command_id, payload)) = data.split_first() else {
        return Ok(());
    };

    _ = match Command::try_from(command_id) {
        Ok(cmd) => dispatch(cmd, payload),
        Err(_unknown) => {
            // TODO: Add Logging
            Ok(())
        }
    };

    Ok(())
}

#[cfg(desktop)]
fn dispatch(cmd: Command, payload: &[u8]) -> io::Result<()> {
    match cmd {
        Command::Shutdown | Command::ShutdownAll => commands::shutdown::shutdown(),
        Command::Reboot => commands::reboot::reboot(),

        Command::MouseMove => {
            let p: MouseMove = payload::decode(payload)?;
            control::mouse::move_mouse(p.dx, p.dy);
        }
        Command::MouseClick => {
            let p: MouseClick = payload::decode(payload)?;
            control::mouse::button_click(p);
        }

        Command::MouseScroll => {
            let p: MouseScroll = payload::decode(payload)?;
            control::mouse::scroll(p);
        }
        Command::MouseZoom => {
            let p: MouseZoom = payload::decode(payload)?;
            control::mouse::zoom(p);
        }
        Command::Volume => {
            let p: VolumeControl = payload::decode(payload)?;
            control::volume::control_volume(p);
        }
        Command::Media => {
            let p: MediaControl = payload::decode(payload)?;
            control::media::control_media(p);
        }
        Command::KeyText => {
            let p: KeyText = payload::decode(payload)?;
            control::keyboard::type_text(p);
        }
        Command::KeyEvent => {
            let mut p: KeyEvent = payload::decode(payload)?;
            if p.action.is_none() {
                p.action = Some(crate::protocol::payload::ClickAction::Click);
            }
            control::keyboard::send_key_event(p);
        }
    }
    Ok(())
}

#[cfg(not(desktop))]
fn dispatch(cmd: Command, payload: &[u8]) -> io::Result<()> {
    let _ = (cmd, payload);
    Ok(())
}
