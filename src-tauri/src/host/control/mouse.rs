use enigo::{Axis, Button, Coordinate, Direction, Key, Keyboard, Mouse};

use crate::{
    host::control::input::get_enigo,
    protocol::payload::{ClickAction, MouseButton, MouseClick, MouseScroll, MouseZoom},
};

pub fn move_mouse(x: i32, y: i32) {
    let enigo = get_enigo();

    if let Err(err) =
        enigo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .move_mouse(x, y, Coordinate::Rel)
    {
        log::warn!("Failed to move mouse ({x}, {y}): {err}");
    }
}

pub fn button_click(mouse: MouseClick) {
    let button = match mouse.button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
    };

    let direction = match mouse.action {
        ClickAction::Click => Direction::Click,
        ClickAction::Press => Direction::Press,
        ClickAction::Release => Direction::Release,
    };

    let mut enigo = get_enigo().lock().unwrap_or_else(|e| e.into_inner());
    if let Err(err) = enigo.button(button, direction) {
        log::warn!("Failed to send mouse button {button:?} ({direction:?}): {err}");
    }
}

pub fn scroll(mouse_scroll: MouseScroll) {
    let mut enigo = get_enigo().lock().unwrap_or_else(|e| e.into_inner());
    let axis = match mouse_scroll.axis {
        1 => Axis::Vertical,
        0 => Axis::Horizontal,
        _ => Axis::Vertical,
    };

    if let Err(err) = enigo.scroll(mouse_scroll.amount, axis) {
        log::warn!(
            "Failed to scroll ({axis:?}, {}): {err}",
            mouse_scroll.amount
        );
    }
}

pub fn zoom(mouse_zoom: MouseZoom) {
    if mouse_zoom.delta == 0 {
        return;
    }

    let mut enigo = get_enigo().lock().unwrap_or_else(|e| e.into_inner());

    #[cfg(not(target_os = "macos"))]
    {
        let step = mouse_zoom.delta.clamp(-20, 20);
        if let Err(err) = enigo.key(Key::Control, Direction::Press) {
            log::warn!("Failed to press Control for zoom: {err}");
        }
        if let Err(err) = enigo.scroll(-step, Axis::Vertical) {
            log::warn!("Failed to scroll for zoom ({step}): {err}");
        }
        if let Err(err) = enigo.key(Key::Control, Direction::Release) {
            log::warn!("Failed to release Control after zoom: {err}");
        }
    }

    #[cfg(target_os = "macos")]
    {
        let steps = mouse_zoom.delta.clamp(-10, 10);
        let key = if steps > 0 {
            Key::Unicode('+')
        } else {
            Key::Unicode('-')
        };
        if let Err(err) = enigo.key(Key::Meta, Direction::Press) {
            log::warn!("Failed to press Meta for zoom: {err}");
        }
        for _ in 0..steps.unsigned_abs() {
            if let Err(err) = enigo.key(key, Direction::Click) {
                log::warn!("Failed to send zoom key: {err}");
            }
        }
        if let Err(err) = enigo.key(Key::Meta, Direction::Release) {
            log::warn!("Failed to release Meta after zoom: {err}");
        }
    }
}
