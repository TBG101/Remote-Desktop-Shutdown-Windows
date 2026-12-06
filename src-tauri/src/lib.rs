use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Manager, State};

mod client;
mod host;
mod identity;
mod protocol;
mod tls;

use client::discovery::{get_hosts, start_discovery, stop_discovery, DiscoveryState};
use client::remote::{
    connect_host, disconnect_host, send_key_event, send_key_text, send_media, send_mouse_click,
    send_mouse_move, send_mouse_scroll, send_mouse_zoom, send_reboot, send_shutdown, send_volume,
    RemoteState,
};
use client::transfer::{cancel_transfer, send_files, TransferState};
use host::transfer::history::{DownloadHistoryEntry, DownloadHistoryStore};
use identity::{generate_identity, get_device_fingerprint, load_or_create_identity, IdentityState};

struct HistoryState(Arc<DownloadHistoryStore>);

#[tauri::command]
fn get_download_history(state: State<'_, HistoryState>) -> Vec<DownloadHistoryEntry> {
    state.0.list()
}

#[tauri::command]
fn delete_download_history_entry(
    id: String,
    state: State<'_, HistoryState>,
) -> Result<Vec<DownloadHistoryEntry>, String> {
    state.0.delete(&id)
}

#[tauri::command]
fn clear_download_history(
    state: State<'_, HistoryState>,
) -> Result<Vec<DownloadHistoryEntry>, String> {
    state.0.clear()
}

#[tauri::command]
fn open_download_location(path: String) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let target = std::path::Path::new(&path);
        if !target.exists() {
            return Err("File no longer exists on disk".to_string());
        }

        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer")
                .arg(format!("/select,{}", target.display()))
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {e}"))?;
            return Ok(());
        }

        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg("-R")
                .arg(target)
                .spawn()
                .map_err(|e| format!("Failed to open Finder: {e}"))?;
            return Ok(());
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let dir = target.parent().unwrap_or(target);
            std::process::Command::new("xdg-open")
                .arg(dir)
                .spawn()
                .map_err(|e| format!("Failed to open file manager: {e}"))?;
            return Ok(());
        }
    }

    #[cfg(not(desktop))]
    {
        let _ = path;
        Err("Opening file location is not supported on this platform".to_string())
    }
}

#[cfg(desktop)]
fn setup_desktop(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri_plugin_autostart::ManagerExt;

    if let Err(err) = app.autolaunch().enable() {
        eprintln!("Failed to enable autostart: {err}");
    }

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

fn resolve_transfer_dir(app: &tauri::App) -> PathBuf {
    app.path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .or_else(|_| app.path().app_cache_dir())
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("RemoteControl")
}

fn resolve_app_data_dir(app: &tauri::App) -> PathBuf {
    app.path()
        .app_data_dir()
        .or_else(|_| app.path().app_cache_dir())
        .unwrap_or_else(|_| std::env::temp_dir().join("RemoteControl"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg_attr(not(desktop), allow(unused_mut))]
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
            let app_data_dir = resolve_app_data_dir(app);
            let device_identity = match load_or_create_identity(&app_data_dir) {
                Ok(identity) => identity,
                Err(err) => {
                    eprintln!("Failed to persist device identity: {err}; using ephemeral identity");
                    generate_identity().expect("ephemeral device identity generation failed")
                }
            };
            let host_identity = device_identity.clone();
            app.manage(IdentityState::new(device_identity));

            let history_store = Arc::new(DownloadHistoryStore::load_or_create(&app_data_dir));
            app.manage(HistoryState(Arc::clone(&history_store)));

            let transfer_dir = resolve_transfer_dir(app);
            host::start_host_daemon(
                transfer_dir,
                host_identity,
                history_store,
                app.handle().clone(),
            );

            #[cfg(desktop)]
            setup_desktop(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_device_fingerprint,
            start_discovery,
            stop_discovery,
            get_hosts,
            connect_host,
            disconnect_host,
            send_mouse_move,
            send_mouse_click,
            send_mouse_scroll,
            send_mouse_zoom,
            send_volume,
            send_media,
            send_key_text,
            send_key_event,
            send_shutdown,
            send_reboot,
            send_files,
            cancel_transfer,
            get_download_history,
            delete_download_history_entry,
            clear_download_history,
            open_download_location,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
