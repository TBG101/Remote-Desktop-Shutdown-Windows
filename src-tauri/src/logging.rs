use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

pub const LOG_FILE_STEM: &str = "remote-control";
const MAX_LOG_FILE_SIZE: u128 = 5 * 1024 * 1024;
const KEEP_ROTATED_FILES: usize = 5;
const DEFAULT_MAX_LINES: usize = 400;
const MAX_ALLOWED_LINES: usize = 2000;
const MAX_READ_BYTES: u64 = 256 * 1024;

static VERBOSE_LOGGING: AtomicBool = AtomicBool::new(false);

pub fn set_verbose_logging(enabled: bool) {
    VERBOSE_LOGGING.store(enabled, Ordering::Relaxed);
}

pub fn is_verbose_logging() -> bool {
    VERBOSE_LOGGING.load(Ordering::Relaxed)
}

/// Formats a certificate fingerprint into an 8-char `XXXX-XXXX` prefix for log lines.
pub fn short_fp(fp: &str) -> String {
    let clean = fp.trim();
    if clean.len() < 8 {
        clean.to_string()
    } else {
        format!("{}-{}", &clean[..4], &clean[4..8])
    }
}

/// Evaluates whether a log record should be emitted given current verbosity and build mode.
pub fn should_log(target: &str, level: log::Level, verbose: bool, is_dev: bool) -> bool {
    let is_app_target = target.starts_with("remote_shutdown") || target.starts_with("webview");
    if is_app_target {
        if verbose || is_dev {
            level <= log::Level::Debug
        } else {
            level <= log::Level::Info
        }
    } else if target.starts_with("quinn")
        || target.starts_with("h3")
        || target.starts_with("mdns_sd")
        || target.starts_with("rustls")
    {
        if verbose {
            level <= log::Level::Info
        } else {
            level <= log::Level::Warn
        }
    } else if verbose {
        level <= log::Level::Info
    } else {
        level <= log::Level::Warn
    }
}

pub fn build_plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::LogDir {
                file_name: Some(LOG_FILE_STEM.to_string()),
            }),
        ])
        .max_file_size(MAX_LOG_FILE_SIZE)
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_ROTATED_FILES))
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .level(log::LevelFilter::Debug)
        .filter(|metadata| {
            should_log(
                metadata.target(),
                metadata.level(),
                is_verbose_logging(),
                crate::is_dev_build(),
            )
        })
        .build()
}

pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };

        log::error!(
            target: "remote_shutdown_lib::panic",
            "PANIC on thread '{thread}' at {location}: {payload}"
        );

        previous(info);
    }));
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogSnapshot {
    pub log_dir: String,
    pub active_file: Option<String>,
    pub lines: Vec<String>,
    pub total_bytes: u64,
    pub truncated: bool,
}

fn find_active_log_file(log_dir: &Path) -> Option<PathBuf> {
    let primary = log_dir.join(format!("{LOG_FILE_STEM}.log"));
    if primary.is_file() {
        return Some(primary);
    }

    let entries = fs::read_dir(log_dir).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_log = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("log"));
        if !is_log {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        if best
            .as_ref()
            .is_none_or(|(best_time, _)| modified > *best_time)
        {
            best = Some((modified, path));
        }
    }

    best.map(|(_, p)| p)
}

pub fn read_recent_logs_from_dir(log_dir: &Path, max_lines: usize) -> Result<LogSnapshot, String> {
    let clamped_lines = max_lines.clamp(1, MAX_ALLOWED_LINES);
    let log_dir_str = log_dir.to_string_lossy().into_owned();

    if !log_dir.exists() {
        return Ok(LogSnapshot {
            log_dir: log_dir_str,
            active_file: None,
            lines: Vec::new(),
            total_bytes: 0,
            truncated: false,
        });
    }

    let Some(active_path) = find_active_log_file(log_dir) else {
        return Ok(LogSnapshot {
            log_dir: log_dir_str,
            active_file: None,
            lines: Vec::new(),
            total_bytes: 0,
            truncated: false,
        });
    };

    let mut file = File::open(&active_path)
        .map_err(|e| format!("Failed to open log file '{}': {e}", active_path.display()))?;
    let total_bytes = file
        .metadata()
        .map_err(|e| format!("Failed to read log metadata: {e}"))?
        .len();

    let mut byte_truncated = false;
    if total_bytes > MAX_READ_BYTES {
        byte_truncated = true;
        file.seek(SeekFrom::End(-(MAX_READ_BYTES as i64)))
            .map_err(|e| format!("Failed to seek log file: {e}"))?;
    }

    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read log file: {e}"))?;

    let text = String::from_utf8_lossy(&buf);
    let mut all_lines: Vec<&str> = text.lines().collect();
    if byte_truncated && !all_lines.is_empty() {
        // Drop partial leading line produced by seeking mid-line.
        all_lines.remove(0);
    }

    let line_truncated = all_lines.len() > clamped_lines;
    let start = all_lines.len().saturating_sub(clamped_lines);
    let lines = all_lines[start..]
        .iter()
        .map(|s| (*s).to_string())
        .collect();

    Ok(LogSnapshot {
        log_dir: log_dir_str,
        active_file: Some(active_path.to_string_lossy().into_owned()),
        lines,
        total_bytes,
        truncated: byte_truncated || line_truncated,
    })
}

fn is_log_archive_entry(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name.ends_with(".log") || name.contains(".log.")
}

pub fn clear_logs_in_dir(log_dir: &Path) -> Result<(), String> {
    if !log_dir.exists() {
        return Ok(());
    }

    let primary_name = format!("{LOG_FILE_STEM}.log");
    let entries = fs::read_dir(log_dir)
        .map_err(|e| format!("Failed to read log directory '{}': {e}", log_dir.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || !is_log_archive_entry(&path) {
            continue;
        }
        let is_primary = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == primary_name);

        if is_primary {
            if let Err(err) = OpenOptions::new().write(true).truncate(true).open(&path) {
                log::warn!(
                    "Failed to truncate active log file '{}': {err}",
                    path.display()
                );
            }
        } else if let Err(err) = fs::remove_file(&path) {
            log::warn!(
                "Failed to remove rotated log file '{}': {err}",
                path.display()
            );
        }
    }

    Ok(())
}

#[tauri::command]
pub fn get_recent_logs(app: AppHandle, max_lines: Option<usize>) -> Result<LogSnapshot, String> {
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| format!("Failed to resolve log directory: {e}"))?;
    read_recent_logs_from_dir(&log_dir, max_lines.unwrap_or(DEFAULT_MAX_LINES))
}

#[tauri::command]
pub fn clear_logs(app: AppHandle) -> Result<(), String> {
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| format!("Failed to resolve log directory: {e}"))?;
    clear_logs_in_dir(&log_dir)?;
    log::info!("Logs cleared by user");
    Ok(())
}

#[tauri::command]
pub fn open_log_folder(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let log_dir = app
            .path()
            .app_log_dir()
            .map_err(|e| format!("Failed to resolve log directory: {e}"))?;
        fs::create_dir_all(&log_dir).map_err(|e| format!("Failed to create log directory: {e}"))?;

        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer")
                .arg(&log_dir)
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {e}"))?;
            Ok(())
        }

        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(&log_dir)
                .spawn()
                .map_err(|e| format!("Failed to open Finder: {e}"))?;
            Ok(())
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            std::process::Command::new("xdg-open")
                .arg(&log_dir)
                .spawn()
                .map_err(|e| format!("Failed to open file manager: {e}"))?;
            Ok(())
        }
    }

    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Opening log folder is not supported on this platform".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn unique_temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("rdesk_log_test_{}", Uuid::new_v4()))
    }

    #[test]
    fn should_log_respects_targets_and_modes() {
        // Release + non-verbose: app Info allowed, app Debug denied, noisy deps Warn only
        assert!(should_log(
            "remote_shutdown_lib::host",
            log::Level::Info,
            false,
            false
        ));
        assert!(!should_log(
            "remote_shutdown_lib::host",
            log::Level::Debug,
            false,
            false
        ));
        assert!(should_log(
            "webview:src/App.tsx",
            log::Level::Error,
            false,
            false
        ));
        assert!(!should_log(
            "webview:src/App.tsx",
            log::Level::Debug,
            false,
            false
        ));
        assert!(should_log(
            "quinn::endpoint",
            log::Level::Warn,
            false,
            false
        ));
        assert!(!should_log(
            "quinn::endpoint",
            log::Level::Info,
            false,
            false
        ));
        assert!(!should_log(
            "mdns_sd::service",
            log::Level::Info,
            false,
            false
        ));

        // Dev build: app Debug allowed, noisy deps still Warn only unless verbose
        assert!(should_log(
            "remote_shutdown_lib::host",
            log::Level::Debug,
            false,
            true
        ));
        assert!(should_log("webview", log::Level::Debug, false, true));
        assert!(!should_log(
            "quinn::endpoint",
            log::Level::Info,
            false,
            true
        ));

        // Verbose mode: app Debug + deps Info allowed
        assert!(should_log(
            "remote_shutdown_lib::host",
            log::Level::Debug,
            true,
            false
        ));
        assert!(should_log("quinn::endpoint", log::Level::Info, true, false));
        assert!(should_log(
            "mdns_sd::service",
            log::Level::Info,
            true,
            false
        ));
        assert!(!should_log(
            "mdns_sd::service",
            log::Level::Debug,
            true,
            false
        ));
    }

    #[test]
    fn reads_empty_snapshot_when_dir_or_file_missing() {
        let dir = unique_temp_dir();
        let snap = read_recent_logs_from_dir(&dir, 100).expect("missing dir returns empty");
        assert!(snap.active_file.is_none());
        assert!(snap.lines.is_empty());
        assert_eq!(snap.total_bytes, 0);
        assert!(!snap.truncated);

        fs::create_dir_all(&dir).unwrap();
        let snap2 = read_recent_logs_from_dir(&dir, 100).expect("empty dir returns empty");
        assert!(snap2.active_file.is_none());
        assert!(snap2.lines.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_tail_with_line_and_byte_truncation() {
        let dir = unique_temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let log_path = dir.join(format!("{LOG_FILE_STEM}.log"));

        let mut content = String::new();
        for idx in 1..=25 {
            content.push_str(&format!("[INFO] line {idx}\n"));
        }
        fs::write(&log_path, &content).unwrap();

        let snap = read_recent_logs_from_dir(&dir, 10).unwrap();
        assert!(snap.truncated);
        assert_eq!(snap.lines.len(), 10);
        assert_eq!(snap.lines[0], "[INFO] line 16");
        assert_eq!(snap.lines[9], "[INFO] line 25");

        // Now write >256 KB so byte truncation triggers
        let big_line = format!("[INFO] {}\n", "x".repeat(500));
        let mut big_content = String::new();
        for _ in 0..700 {
            big_content.push_str(&big_line);
        }
        big_content.push_str("[INFO] final_marker\n");
        fs::write(&log_path, &big_content).unwrap();

        let big_snap = read_recent_logs_from_dir(&dir, 50).unwrap();
        assert!(big_snap.truncated);
        assert!(big_snap.total_bytes > MAX_READ_BYTES);
        assert_eq!(big_snap.lines.len(), 50);
        assert_eq!(
            big_snap.lines.last().map(String::as_str),
            Some("[INFO] final_marker")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_logs_truncates_active_and_removes_rotated() {
        let dir = unique_temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let primary = dir.join(format!("{LOG_FILE_STEM}.log"));
        let rotated = dir.join(format!("{LOG_FILE_STEM}.log.1"));
        let rotated_alt = dir.join(format!("{LOG_FILE_STEM}_2026.log"));
        let unrelated = dir.join("keep.txt");

        fs::write(&primary, "active log\n").unwrap();
        fs::write(&rotated, "old log 1\n").unwrap();
        fs::write(&rotated_alt, "old log 2\n").unwrap();
        fs::write(&unrelated, "do not delete\n").unwrap();

        clear_logs_in_dir(&dir).unwrap();

        assert!(primary.exists());
        assert_eq!(fs::read_to_string(&primary).unwrap(), "");
        assert!(!rotated.exists());
        assert!(!rotated_alt.exists());
        assert!(unrelated.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
