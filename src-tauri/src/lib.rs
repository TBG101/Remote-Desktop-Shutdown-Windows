mod client;
#[cfg(desktop)]
mod host;
mod protocol;

use client::discovery::{get_hosts, start_discovery, stop_discovery, DiscoveryState};
use client::remote::{
    connect_host, disconnect_host, send_key_event, send_key_text, send_media, send_mouse_click,
    send_mouse_move, send_mouse_scroll, send_reboot, send_shutdown, send_volume, RemoteState,
};
use client::transfer::{cancel_transfer, send_files, TransferState};

#[cfg(desktop)]
fn setup_desktop(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::Manager;
    use tauri_plugin_autostart::ManagerExt;

    if let Err(err) = app.autolaunch().enable() {
        eprintln!("Failed to enable autostart: {err}");
    }

    host::start_host_daemon();

    let show_item = MenuItemBuilder::with_id("show", "Show").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&show_item, &quit_item])
        .build()?;

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Remote Control")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => {
                host::discovery::advertise::shutdown();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(window) = tray.app_handle().get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        tray_builder = tray_builder.icon(icon);
    }

    tray_builder.build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init());

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ));
    }

    builder
        .manage(DiscoveryState::new())
        .manage(RemoteState::new())
        .manage(TransferState::new())
        .setup(|app| {
            #[cfg(desktop)]
            setup_desktop(app)?;
            #[cfg(not(desktop))]
            let _ = app;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_discovery,
            stop_discovery,
            get_hosts,
            connect_host,
            disconnect_host,
            send_mouse_move,
            send_mouse_click,
            send_mouse_scroll,
            send_volume,
            send_media,
            send_key_text,
            send_key_event,
            send_shutdown,
            send_reboot,
            send_files,
            cancel_transfer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
