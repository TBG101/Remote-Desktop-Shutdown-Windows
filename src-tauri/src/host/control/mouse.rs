use enigo::{Axis, Button, Coordinate, Direction, Key, Keyboard, Mouse};

use crate::{
    host::control::input::get_enigo,
    protocol::payload::{ClickAction, MouseButton, MouseClick, MouseScroll, MouseZoom},
};

pub fn move_mouse(x: i32, y: i32) {
    let enigo = get_enigo();

    let _ = enigo.lock().unwrap().move_mouse(x, y, Coordinate::Rel);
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

    let mut enigo = get_enigo().lock().unwrap();
    let _ = enigo.button(button, direction);
}

pub fn scroll(mouse_scroll: MouseScroll) {
    let mut enigo = get_enigo().lock().unwrap();
    let axis = match mouse_scroll.axis {
        1 => Axis::Vertical,
        0 => Axis::Horizontal,
        _ => Axis::Vertical,
    };

    let _ = enigo.scroll(mouse_scroll.amount, axis);
}

pub fn zoom(mouse_zoom: MouseZoom) {
    if mouse_zoom.delta == 0 {
        return;
    }

    let mut enigo = get_enigo().lock().unwrap();

    #[cfg(not(target_os = "macos"))]
    {
        let step = mouse_zoom.delta.clamp(-20, 20);
        let _ = enigo.key(Key::Control, Direction::Press);
        let _ = enigo.scroll(-step, Axis::Vertical);
        let _ = enigo.key(Key::Control, Direction::Release);
    }

    #[cfg(target_os = "macos")]
    {
        let steps = mouse_zoom.delta.clamp(-10, 10);
        let key = if steps > 0 {
            Key::Unicode('+')
        } else {
            Key::Unicode('-')
        };
        let _ = enigo.key(Key::Meta, Direction::Press);
        for _ in 0..steps.unsigned_abs() {
            let _ = enigo.key(key, Direction::Click);
        }
        let _ = enigo.key(Key::Meta, Direction::Release);
    }
}
