use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

const SETTINGS_FILE_NAME: &str = "settings.json";
const SETTINGS_TEMP_FILE_NAME: &str = "settings.json.tmp";

pub const DEFAULT_POINTER_SENSITIVITY: f32 = 1.4;
pub const MIN_POINTER_SENSITIVITY: f32 = 0.5;
pub const MAX_POINTER_SENSITIVITY: f32 = 3.0;

pub const DEFAULT_SCROLL_SENSITIVITY: f32 = 0.65;
pub const MIN_SCROLL_SENSITIVITY: f32 = 0.25;
pub const MAX_SCROLL_SENSITIVITY: f32 = 2.5;

const MAX_DEVICE_NAME_CHARS: usize = 64;

/// Persistent application settings shared between the Rust host daemon and React frontend.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub pointer_sensitivity: f32,
    pub scroll_sensitivity: f32,
    pub natural_scrolling: bool,
    pub show_scroll_strip: bool,
    pub haptic_feedback: bool,
    pub confirm_power_actions: bool,
    pub download_dir: Option<String>,
    pub record_download_history: bool,
    pub launch_at_startup: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub discoverable: bool,
    pub allow_remote_input: bool,
    pub allow_remote_power: bool,
    pub device_name: Option<String>,
    pub verbose_logging: bool,
    pub auto_check_updates: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            pointer_sensitivity: DEFAULT_POINTER_SENSITIVITY,
            scroll_sensitivity: DEFAULT_SCROLL_SENSITIVITY,
            natural_scrolling: false,
            show_scroll_strip: true,
            haptic_feedback: true,
            confirm_power_actions: true,
            download_dir: None,
            record_download_history: true,
            launch_at_startup: true,
            start_minimized: false,
            close_to_tray: true,
            discoverable: true,
            allow_remote_input: true,
            allow_remote_power: true,
            device_name: None,
            verbose_logging: false,
            auto_check_updates: true,
        }
    }
}

impl AppSettings {
    /// Clamps numeric fields and normalizes optional strings.
    pub fn sanitize(mut self) -> Self {
        self.pointer_sensitivity = if self.pointer_sensitivity.is_finite() {
            self.pointer_sensitivity
                .clamp(MIN_POINTER_SENSITIVITY, MAX_POINTER_SENSITIVITY)
        } else {
            DEFAULT_POINTER_SENSITIVITY
        };

        self.scroll_sensitivity = if self.scroll_sensitivity.is_finite() {
            self.scroll_sensitivity
                .clamp(MIN_SCROLL_SENSITIVITY, MAX_SCROLL_SENSITIVITY)
        } else {
            DEFAULT_SCROLL_SENSITIVITY
        };

        self.device_name = self.device_name.and_then(|raw| {
            let trimmed: String = raw.trim().chars().take(MAX_DEVICE_NAME_CHARS).collect();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });

        self.download_dir = self.download_dir.and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        });

        self
    }
}

/// Platform and identity metadata exposed to the frontend settings UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub platform: String,
    pub is_desktop: bool,
    pub is_dev: bool,
    pub app_version: String,
    pub default_download_dir: String,
    pub default_device_name: String,
    pub fingerprint: String,
}

/// Thread-safe, disk-backed settings store.
pub struct SettingsStore {
    storage_dir: Option<PathBuf>,
    settings: RwLock<AppSettings>,
}

impl SettingsStore {
    /// Loads persisted settings from `app_data_dir`, falling back to defaults if
    /// missing or corrupted.
    pub fn load_or_create(app_data_dir: &Path) -> Self {
        let path = app_data_dir.join(SETTINGS_FILE_NAME);
        let settings = match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<AppSettings>(&raw) {
                Ok(parsed) => parsed.sanitize(),
                Err(err) => {
                    log::warn!(
                        "Failed to parse settings at {}: {err}; using defaults",
                        path.display()
                    );
                    AppSettings::default()
                }
            },
            Err(_) => AppSettings::default(),
        };

        Self {
            storage_dir: Some(app_data_dir.to_path_buf()),
            settings: RwLock::new(settings),
        }
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn in_memory() -> Self {
        Self::in_memory_with(AppSettings::default())
    }

    #[cfg(test)]
    pub fn in_memory_with(settings: AppSettings) -> Self {
        Self {
            storage_dir: None,
            settings: RwLock::new(settings.sanitize()),
        }
    }

    pub fn get(&self) -> AppSettings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn update(&self, next: AppSettings) -> Result<AppSettings, String> {
        let sanitized = next.sanitize();
        self.persist(&sanitized)?;
        let mut guard = self.settings.write().unwrap_or_else(|e| e.into_inner());
        *guard = sanitized.clone();
        Ok(sanitized)
    }

    pub fn reset(&self) -> Result<AppSettings, String> {
        self.update(AppSettings::default())
    }

    pub fn resolve_download_dir(&self, default_dir: &Path) -> PathBuf {
        let current = self.get();
        match current.download_dir {
            Some(ref custom) if !custom.trim().is_empty() => PathBuf::from(custom),
            _ => default_dir.to_path_buf(),
        }
    }

    fn persist(&self, settings: &AppSettings) -> Result<(), String> {
        let Some(dir) = &self.storage_dir else {
            return Ok(());
        };

        fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create app data dir for settings: {e}"))?;

        let temp_path = dir.join(SETTINGS_TEMP_FILE_NAME);
        let final_path = dir.join(SETTINGS_FILE_NAME);

        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;

        fs::write(&temp_path, json.as_bytes())
            .map_err(|e| format!("Failed to write temp settings: {e}"))?;

        fs::rename(&temp_path, &final_path)
            .map_err(|e| format!("Failed to persist settings: {e}"))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn unique_temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("twinlink_settings_test_{}", Uuid::new_v4()))
    }

    #[test]
    fn loads_defaults_when_missing_and_persists_round_trip() {
        let dir = unique_temp_dir();
        let store = SettingsStore::load_or_create(&dir);
        assert_eq!(store.get(), AppSettings::default());

        let updated = AppSettings {
            pointer_sensitivity: 2.2,
            scroll_sensitivity: 1.5,
            natural_scrolling: true,
            show_scroll_strip: false,
            haptic_feedback: false,
            confirm_power_actions: false,
            download_dir: Some("D:\\Drops".to_string()),
            record_download_history: false,
            launch_at_startup: false,
            start_minimized: true,
            close_to_tray: false,
            discoverable: false,
            allow_remote_input: false,
            allow_remote_power: false,
            device_name: Some("Living Room PC".to_string()),
            verbose_logging: true,
            auto_check_updates: false,
        };

        let saved = store
            .update(updated.clone())
            .expect("update should persist");
        assert_eq!(saved, updated);

        let reloaded = SettingsStore::load_or_create(&dir);
        assert_eq!(reloaded.get(), updated);

        let reset = reloaded.reset().expect("reset should persist");
        assert_eq!(reset, AppSettings::default());
        assert_eq!(
            SettingsStore::load_or_create(&dir).get(),
            AppSettings::default()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deserializes_partial_json_using_defaults() {
        let dir = unique_temp_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(SETTINGS_FILE_NAME),
            r#"{ "naturalScrolling": true, "deviceName": "Studio" }"#,
        )
        .unwrap();

        let store = SettingsStore::load_or_create(&dir);
        let loaded = store.get();
        assert!(loaded.natural_scrolling);
        assert_eq!(loaded.device_name.as_deref(), Some("Studio"));
        assert_eq!(loaded.pointer_sensitivity, DEFAULT_POINTER_SENSITIVITY);
        assert!(loaded.discoverable);
        assert!(loaded.launch_at_startup);
        assert!(!loaded.verbose_logging);
        assert!(loaded.auto_check_updates);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitizes_bounds_and_strings() {
        let dirty = AppSettings {
            pointer_sensitivity: 99.0,
            scroll_sensitivity: f32::NAN,
            device_name: Some(format!("  {}  ", "a".repeat(80))),
            download_dir: Some("   ".to_string()),
            ..AppSettings::default()
        };

        let clean = dirty.sanitize();
        assert_eq!(clean.pointer_sensitivity, MAX_POINTER_SENSITIVITY);
        assert_eq!(clean.scroll_sensitivity, DEFAULT_SCROLL_SENSITIVITY);
        assert_eq!(clean.device_name.as_deref().map(str::len), Some(64));
        assert_eq!(clean.download_dir, None);

        let too_low = AppSettings {
            pointer_sensitivity: 0.01,
            scroll_sensitivity: -5.0,
            ..AppSettings::default()
        }
        .sanitize();
        assert_eq!(too_low.pointer_sensitivity, MIN_POINTER_SENSITIVITY);
        assert_eq!(too_low.scroll_sensitivity, MIN_SCROLL_SENSITIVITY);
    }

    #[test]
    fn recovers_from_corrupted_json() {
        let dir = unique_temp_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(SETTINGS_FILE_NAME), "{not valid json").unwrap();

        let store = SettingsStore::load_or_create(&dir);
        assert_eq!(store.get(), AppSettings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_download_dir_with_fallback() {
        let default_dir = PathBuf::from("/tmp/default_dl");
        let store = SettingsStore::in_memory();
        assert_eq!(store.resolve_download_dir(&default_dir), default_dir);

        store
            .update(AppSettings {
                download_dir: Some("/tmp/custom_dl".to_string()),
                ..AppSettings::default()
            })
            .unwrap();
        assert_eq!(
            store.resolve_download_dir(&default_dir),
            PathBuf::from("/tmp/custom_dl")
        );
    }
}
