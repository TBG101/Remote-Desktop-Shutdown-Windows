use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

mod client;
mod host;
mod identity;
mod logging;
mod protocol;
mod settings;
mod tls;
mod updater;

use client::discovery::{get_hosts, start_discovery, stop_discovery, DiscoveryState};
use client::remote::{
    connect_host, disconnect_host, send_key_event, send_key_text, send_media, send_mouse_click,
    send_mouse_move, send_mouse_scroll, send_mouse_zoom, send_reboot, send_shutdown, send_volume,
    RemoteState,
};
use client::transfer::{cancel_transfer, send_files, TransferState};
use host::transfer::history::{DownloadHistoryEntry, DownloadHistoryStore};
use identity::{generate_identity, get_device_fingerprint, load_or_create_identity, IdentityState};
use logging::{clear_logs, get_recent_logs, open_log_folder};
use settings::{AppSettings, RuntimeInfo, SettingsStore};
use updater::{check_for_update, install_update, UpdaterState};

static DEV_BUILD: AtomicBool = AtomicBool::new(cfg!(debug_assertions));

pub(crate) fn is_dev_build() -> bool {
    DEV_BUILD.load(Ordering::Relaxed)
}

struct HistoryState(Arc<DownloadHistoryStore>);

struct SettingsState {
    store: Arc<SettingsStore>,
    default_download_dir: PathBuf,
}

#[tauri::command]
fn get_settings(state: State<'_, SettingsState>) -> AppSettings {
    state.store.get()
}

fn apply_side_effects(app: &AppHandle, prev: &AppSettings, saved: &AppSettings, fingerprint: &str) {
    #[cfg(desktop)]
    {
        if !is_dev_build() && prev.launch_at_startup != saved.launch_at_startup {
            use tauri_plugin_autostart::ManagerExt;
            let res = if saved.launch_at_startup {
                app.autolaunch().enable()
            } else {
                app.autolaunch().disable()
            };
            if let Err(err) = res {
                log::warn!("Failed to update autostart setting: {err}");
            }
        }
    }

    if prev.verbose_logging != saved.verbose_logging {
        logging::set_verbose_logging(saved.verbose_logging);
        log::info!(
            "Verbose logging {}",
            if saved.verbose_logging {
                "enabled"
            } else {
                "disabled"
            }
        );
    }

    if prev.discoverable != saved.discoverable || prev.device_name != saved.device_name {
        host::sync_advertisement(saved, fingerprint);
    }

    let _ = app.emit("settings-updated", saved);
}

#[tauri::command]
fn update_settings(
    settings: AppSettings,
    app: AppHandle,
    state: State<'_, SettingsState>,
    identity: State<'_, IdentityState>,
) -> Result<AppSettings, String> {
    let prev = state.store.get();
    let saved = state.store.update(settings)?;
    log::debug!("Settings updated");
    apply_side_effects(&app, &prev, &saved, identity.fingerprint());
    Ok(saved)
}

#[tauri::command]
fn reset_settings(
    app: AppHandle,
    state: State<'_, SettingsState>,
    identity: State<'_, IdentityState>,
) -> Result<AppSettings, String> {
    let prev = state.store.get();
    let saved = state.store.reset()?;
    log::info!("Settings reset to defaults");
    apply_side_effects(&app, &prev, &saved, identity.fingerprint());
    Ok(saved)
}

#[tauri::command]
fn get_runtime_info(
    app: AppHandle,
    state: State<'_, SettingsState>,
    identity: State<'_, IdentityState>,
) -> RuntimeInfo {
    RuntimeInfo {
        platform: std::env::consts::OS.to_string(),
        is_desktop: cfg!(desktop),
        is_dev: is_dev_build(),
        app_version: app.package_info().version.to_string(),
        default_download_dir: state.default_download_dir.to_string_lossy().into_owned(),
        default_device_name: host::default_device_name(),
        fingerprint: identity.fingerprint().to_string(),
    }
}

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
fn setup_desktop(app: &tauri::App, settings: &Arc<SettingsStore>) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri_plugin_autostart::ManagerExt;

    let initial = settings.get();
    if !is_dev_build() {
        let autostart_result = if initial.launch_at_startup {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        };
        if let Err(err) = autostart_result {
            log::warn!("Failed to sync autostart: {err}");
        }
    }

    if let Some(window) = app.get_webview_window("main") {
        if !is_dev_build() && initial.start_minimized {
            let _ = window.hide();
        }

        let window_settings = Arc::clone(settings);
        let window_handle = window.clone();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if !updater::is_updating() && window_settings.get().close_to_tray {
                    api.prevent_close();
                    let _ = window_handle.hide();
                }
            }
        });
    }

    let show_item = MenuItemBuilder::with_id("show", "Show").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&show_item, &quit_item])
        .build()?;

    let tray_tooltip = if is_dev_build() {
        "TwinLink (Dev)"
    } else {
        "TwinLink"
    };

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip(tray_tooltip)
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
    let folder_name = if is_dev_build() {
        "TwinLink-Dev"
    } else {
        "TwinLink"
    };

    app.path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .or_else(|_| app.path().app_cache_dir())
        .unwrap_or_else(|_| std::env::temp_dir())
        .join(folder_name)
}

fn resolve_app_data_dir(app: &tauri::App) -> PathBuf {
    app.path()
        .app_data_dir()
        .or_else(|_| app.path().app_cache_dir())
        .unwrap_or_else(|_| std::env::temp_dir().join("TwinLink"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::install_panic_hook();

    #[cfg_attr(not(desktop), allow(unused_mut))]
    let mut builder = tauri::Builder::default()
        .plugin(logging::build_plugin())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init());

    #[cfg(desktop)]
    {
        use tauri_plugin_window_state::StateFlags;

        builder = builder
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                None,
            ))
            .plugin(
                tauri_plugin_window_state::Builder::default()
                    // Visibility on startup is managed by the `start_minimized` setting.
                    .with_state_flags(StateFlags::all().difference(StateFlags::VISIBLE))
                    .build(),
            )
            .plugin(tauri_plugin_updater::Builder::new().build());
    }

    builder
        .manage(DiscoveryState::new())
        .manage(RemoteState::new())
        .manage(TransferState::new())
        .manage(UpdaterState::new())
        .setup(|app| {
            DEV_BUILD.store(
                cfg!(debug_assertions) || app.config().identifier.ends_with(".dev"),
                Ordering::Relaxed,
            );
            let app_data_dir = resolve_app_data_dir(app);
            let device_identity = match load_or_create_identity(&app_data_dir) {
                Ok(identity) => identity,
                Err(err) => {
                    log::error!("Failed to persist device identity: {err}; using ephemeral identity");
                    generate_identity().expect("ephemeral device identity generation failed")
                }
            };
            let host_identity = device_identity.clone();
            app.manage(IdentityState::new(device_identity));

            let history_store = Arc::new(DownloadHistoryStore::load_or_create(&app_data_dir));
            app.manage(HistoryState(Arc::clone(&history_store)));

            let transfer_dir = resolve_transfer_dir(app);
            let settings_store = Arc::new(SettingsStore::load_or_create(&app_data_dir));
            let initial_settings = settings_store.get();
            logging::set_verbose_logging(initial_settings.verbose_logging);

            let log_dir_display = app
                .path()
                .app_log_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "unavailable".to_string());
            log::info!(
                "Starting TwinLink v{} (os={}, dev={}, verbose={}, fp={}, data_dir={}, transfer_dir={}, log_dir={})",
                app.package_info().version,
                std::env::consts::OS,
                is_dev_build(),
                initial_settings.verbose_logging,
                logging::short_fp(&host_identity.fingerprint),
                app_data_dir.display(),
                transfer_dir.display(),
                log_dir_display
            );

            app.manage(SettingsState {
                store: Arc::clone(&settings_store),
                default_download_dir: transfer_dir.clone(),
            });

            host::start_host_daemon(
                transfer_dir,
                host_identity,
                history_store,
                Arc::clone(&settings_store),
                app.handle().clone(),
            );

            #[cfg(desktop)]
            setup_desktop(app, &settings_store)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_device_fingerprint,
            get_settings,
            update_settings,
            reset_settings,
            get_runtime_info,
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
            get_recent_logs,
            clear_logs,
            open_log_folder,
            check_for_update,
            install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
