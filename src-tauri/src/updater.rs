use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;

#[cfg(target_os = "android")]
use std::path::PathBuf;

pub const UPDATE_PROGRESS_EVENT: &str = "update-progress";

#[cfg(target_os = "android")]
const ANDROID_MANIFEST_URL: &str =
    "https://github.com/TBG101/TwinLink/releases/latest/download/android-latest.json";
#[cfg(target_os = "android")]
const ANDROID_MANIFEST_TIMEOUT_SECS: u64 = 15;
#[cfg(target_os = "android")]
const ANDROID_DOWNLOAD_TIMEOUT_SECS: u64 = 300;

const PROGRESS_THROTTLE_BYTES: u64 = 64 * 1024;
const PROGRESS_THROTTLE_MS: u64 = 100;

#[cfg(desktop)]
static UPDATING: AtomicBool = AtomicBool::new(false);

/// Returns `true` when an update installer is actively taking over the process.
#[cfg(desktop)]
pub fn is_updating() -> bool {
    UPDATING.load(Ordering::Relaxed)
}

/// Result returned to the frontend when checking for an update.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum UpdateCheckResult {
    #[serde(rename_all = "camelCase")]
    Available {
        version: String,
        current_version: String,
        notes: Option<String>,
        pub_date: Option<String>,
        download_size: Option<u64>,
    },
    #[serde(rename_all = "camelCase")]
    UpToDate { current_version: String },
    #[serde(rename_all = "camelCase")]
    DisabledInDev { current_version: String },
}

/// Phase reported on `"update-progress"` events.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub enum UpdateProgressPhase {
    Downloading,
    Verifying,
    Installing,
    PermissionRequired,
    Completed,
    Error,
}

/// Live download / installation progress event payload.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub phase: UpdateProgressPhase,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub message: Option<String>,
}

/// Outcome returned by `install_update`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[allow(dead_code)]
pub enum InstallUpdateOutcome {
    Restarting,
    InstallerLaunched,
    PermissionRequired,
}

/// Parsed Android release manifest (`android-latest.json`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[allow(dead_code)]
pub struct AndroidReleaseManifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[cfg(desktop)]
enum PendingUpdate {
    Desktop(tauri_plugin_updater::Update),
}

#[cfg(target_os = "android")]
struct AndroidPendingUpdate {
    manifest: AndroidReleaseManifest,
    cached_apk_path: Option<PathBuf>,
}

#[cfg(target_os = "android")]
enum PendingUpdate {
    Android(AndroidPendingUpdate),
}

#[cfg(not(any(desktop, target_os = "android")))]
enum PendingUpdate {}

/// Shared Tauri state tracking pending updates and preventing concurrent operations.
pub struct UpdaterState {
    busy: AtomicBool,
    pending: Mutex<Option<PendingUpdate>>,
}

impl UpdaterState {
    pub fn new() -> Self {
        Self {
            busy: AtomicBool::new(false),
            pending: Mutex::new(None),
        }
    }
}

struct BusyGuard<'a>(&'a AtomicBool);

impl<'a> BusyGuard<'a> {
    fn try_acquire(flag: &'a AtomicBool) -> Result<Self, String> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self(flag))
            .map_err(|_| "An update operation is already in progress".to_string())
    }
}

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Emits an `"update-progress"` event to the frontend.
fn emit_progress(
    app: &AppHandle,
    phase: UpdateProgressPhase,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    message: Option<String>,
) {
    let _ = app.emit(
        UPDATE_PROGRESS_EVENT,
        UpdateProgressEvent {
            phase,
            downloaded_bytes,
            total_bytes,
            message,
        },
    );
}

fn should_emit_progress(
    downloaded: u64,
    last_emitted_bytes: u64,
    last_emitted_at: Instant,
    total: Option<u64>,
) -> bool {
    if last_emitted_bytes == 0 && downloaded > 0 {
        return true;
    }
    if total.is_some_and(|t| downloaded >= t) {
        return true;
    }
    downloaded.saturating_sub(last_emitted_bytes) >= PROGRESS_THROTTLE_BYTES
        || last_emitted_at.elapsed() >= Duration::from_millis(PROGRESS_THROTTLE_MS)
}

fn normalize_version_str(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
}

/// Returns `true` when `candidate` is strictly newer than `current` according to SemVer.
#[allow(dead_code)]
pub fn is_newer_version(current: &str, candidate: &str) -> Result<bool, String> {
    let current_ver = Version::parse(normalize_version_str(current))
        .map_err(|e| format!("Invalid current version '{current}': {e}"))?;
    let candidate_ver = Version::parse(normalize_version_str(candidate))
        .map_err(|e| format!("Invalid candidate version '{candidate}': {e}"))?;
    Ok(candidate_ver > current_ver)
}

/// Parses and validates an `android-latest.json` release manifest.
#[allow(dead_code)]
pub fn parse_android_manifest(json: &str) -> Result<AndroidReleaseManifest, String> {
    let mut manifest: AndroidReleaseManifest =
        serde_json::from_str(json).map_err(|e| format!("Invalid update manifest JSON: {e}"))?;

    let clean_version = normalize_version_str(&manifest.version).to_string();
    if clean_version.is_empty() {
        return Err("Update manifest has an empty version".to_string());
    }
    Version::parse(&clean_version).map_err(|e| {
        format!("Update manifest version '{clean_version}' is not valid SemVer: {e}")
    })?;
    manifest.version = clean_version;

    manifest.url = manifest.url.trim().to_string();
    if !manifest.url.starts_with("https://") {
        return Err("Update manifest URL must use HTTPS".to_string());
    }

    let normalized_sha = manifest.sha256.trim().to_ascii_lowercase();
    if normalized_sha.len() != 64 || !normalized_sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Update manifest sha256 must be a 64-character hex string".to_string());
    }
    manifest.sha256 = normalized_sha;

    manifest.notes = manifest.notes.and_then(|n| {
        let trimmed = n.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });

    Ok(manifest)
}

/// Computes the lowercase hex SHA-256 digest of a file and compares it against `expected_hex`.
#[allow(dead_code)]
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<bool, String> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Expected SHA-256 digest must be 64 hex characters".to_string());
    }

    let mut file =
        File::open(path).map_err(|e| format!("Failed to open file for SHA-256 check: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("Failed reading file for SHA-256 check: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    let actual = format_sha256_hex(&hasher.finalize());
    Ok(actual == expected)
}

#[allow(dead_code)]
fn format_sha256_hex(digest: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Checks GitHub Releases for a newer TwinLink version.
#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    state: State<'_, UpdaterState>,
) -> Result<UpdateCheckResult, String> {
    let _guard = BusyGuard::try_acquire(&state.busy)?;
    let current_version = app.package_info().version.to_string();

    if crate::is_dev_build() {
        log::debug!("Skipping update check in development build");
        return Ok(UpdateCheckResult::DisabledInDev { current_version });
    }

    check_platform_update(&app, &state, current_version).await
}

#[cfg(desktop)]
async fn check_platform_update(
    app: &AppHandle,
    state: &UpdaterState,
    current_version: String,
) -> Result<UpdateCheckResult, String> {
    use tauri_plugin_updater::UpdaterExt;

    log::info!("Checking for desktop update (current=v{current_version})");
    let updater = app
        .updater()
        .map_err(|e| format!("Updater unavailable: {e}"))?;

    let check_res = updater
        .check()
        .await
        .map_err(|e| format!("Failed to check for updates: {e}"))?;

    let mut pending = state.pending.lock().await;
    match check_res {
        Some(update) => {
            let version = update.version.clone();
            let notes = update.body.clone();
            let pub_date = update.date.map(|d| d.to_string());
            log::info!("Desktop update available: v{version}");
            *pending = Some(PendingUpdate::Desktop(update));
            Ok(UpdateCheckResult::Available {
                version,
                current_version,
                notes,
                pub_date,
                download_size: None,
            })
        }
        None => {
            *pending = None;
            log::debug!("Desktop app is up to date (v{current_version})");
            Ok(UpdateCheckResult::UpToDate { current_version })
        }
    }
}

#[cfg(target_os = "android")]
#[allow(deprecated)]
fn build_android_http_client(
    current_version: &str,
    timeout_secs: u64,
) -> Result<reqwest::Client, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("TwinLink/{current_version} (Android)"))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

#[cfg(target_os = "android")]
async fn check_platform_update(
    _app: &AppHandle,
    state: &UpdaterState,
    current_version: String,
) -> Result<UpdateCheckResult, String> {
    log::info!("Checking for Android update (current=v{current_version})");
    let client = build_android_http_client(&current_version, ANDROID_MANIFEST_TIMEOUT_SECS)?;
    let resp = client
        .get(ANDROID_MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to reach update server: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Update check returned HTTP status {}",
            resp.status()
        ));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read update manifest: {e}"))?;
    let manifest = parse_android_manifest(&body)?;

    let newer = is_newer_version(&current_version, &manifest.version)?;
    let mut pending = state.pending.lock().await;
    if newer {
        let cached_apk_path = match pending.as_ref() {
            Some(PendingUpdate::Android(prev)) if prev.manifest.version == manifest.version => {
                prev.cached_apk_path.clone()
            }
            _ => None,
        };
        log::info!("Android update available: v{}", manifest.version);
        let result = UpdateCheckResult::Available {
            version: manifest.version.clone(),
            current_version,
            notes: manifest.notes.clone(),
            pub_date: manifest.pub_date.clone(),
            download_size: manifest.size,
        };
        *pending = Some(PendingUpdate::Android(AndroidPendingUpdate {
            manifest,
            cached_apk_path,
        }));
        Ok(result)
    } else {
        *pending = None;
        log::debug!("Android app is up to date (v{current_version})");
        Ok(UpdateCheckResult::UpToDate { current_version })
    }
}

#[cfg(not(any(desktop, target_os = "android")))]
async fn check_platform_update(
    _app: &AppHandle,
    _state: &UpdaterState,
    current_version: String,
) -> Result<UpdateCheckResult, String> {
    Ok(UpdateCheckResult::UpToDate { current_version })
}

/// Downloads and installs the pending update discovered by `check_for_update`.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, UpdaterState>,
) -> Result<InstallUpdateOutcome, String> {
    let _guard = BusyGuard::try_acquire(&state.busy)?;

    if crate::is_dev_build() {
        return Err("Updates are disabled in development builds".to_string());
    }

    install_platform_update(&app, &state).await
}

#[cfg(desktop)]
async fn install_platform_update(
    app: &AppHandle,
    state: &UpdaterState,
) -> Result<InstallUpdateOutcome, String> {
    let update = {
        let mut pending = state.pending.lock().await;
        match pending.take() {
            Some(PendingUpdate::Desktop(update)) => update,
            None => return Err("No pending update. Check for updates first.".to_string()),
        }
    };

    log::info!("Downloading desktop update v{}", update.version);
    emit_progress(app, UpdateProgressPhase::Downloading, 0, None, None);

    let mut downloaded: u64 = 0;
    let mut last_emitted_bytes: u64 = 0;
    let mut last_emitted_at = Instant::now();
    let app_for_chunk = app.clone();
    let app_for_finish = app.clone();

    let result = update
        .download_and_install(
            move |chunk_len, content_len| {
                downloaded = downloaded.saturating_add(chunk_len as u64);
                if should_emit_progress(
                    downloaded,
                    last_emitted_bytes,
                    last_emitted_at,
                    content_len,
                ) {
                    last_emitted_bytes = downloaded;
                    last_emitted_at = Instant::now();
                    emit_progress(
                        &app_for_chunk,
                        UpdateProgressPhase::Downloading,
                        downloaded,
                        content_len,
                        None,
                    );
                }
            },
            move || {
                emit_progress(
                    &app_for_finish,
                    UpdateProgressPhase::Installing,
                    downloaded,
                    Some(downloaded),
                    None,
                );
                // Allow the window to close cleanly even when `close_to_tray` is enabled,
                // and unregister mDNS before the installer terminates the process.
                UPDATING.store(true, Ordering::Relaxed);
                crate::host::discovery::advertise::shutdown();
            },
        )
        .await;

    if let Err(err) = result {
        UPDATING.store(false, Ordering::Relaxed);
        let msg = format!("Failed to install update: {err}");
        log::error!("{msg}");
        *state.pending.lock().await = Some(PendingUpdate::Desktop(update));
        emit_progress(app, UpdateProgressPhase::Error, 0, None, Some(msg.clone()));
        return Err(msg);
    }

    emit_progress(app, UpdateProgressPhase::Completed, 0, None, None);
    app.restart();
}

#[cfg(target_os = "android")]
async fn install_platform_update(
    app: &AppHandle,
    state: &UpdaterState,
) -> Result<InstallUpdateOutcome, String> {
    use futures_util::StreamExt;
    use tauri::Manager;
    use tokio::io::AsyncWriteExt;

    let (manifest, cached_apk_path) = {
        let pending = state.pending.lock().await;
        match pending.as_ref() {
            Some(PendingUpdate::Android(entry)) => {
                (entry.manifest.clone(), entry.cached_apk_path.clone())
            }
            None => return Err("No pending update. Check for updates first.".to_string()),
        }
    };

    let updates_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Failed to resolve cache directory: {e}"))?
        .join("updates");

    let target_apk = updates_dir.join(format!("TwinLink_{}.apk", manifest.version));

    let cached_valid = cached_apk_path
        .as_deref()
        .filter(|p| p.is_file())
        .and_then(|p| verify_file_sha256(p, &manifest.sha256).ok())
        .unwrap_or(false)
        || (target_apk.is_file()
            && verify_file_sha256(&target_apk, &manifest.sha256).unwrap_or(false));

    if !cached_valid {
        cleanup_updates_dir(&updates_dir);
        std::fs::create_dir_all(&updates_dir)
            .map_err(|e| format!("Failed to create updates cache dir: {e}"))?;

        let temp_apk = updates_dir.join(format!("TwinLink_{}.apk.tmp", manifest.version));
        let _ = std::fs::remove_file(&temp_apk);

        let current_version = app.package_info().version.to_string();
        let client = build_android_http_client(&current_version, ANDROID_DOWNLOAD_TIMEOUT_SECS)?;

        log::info!("Downloading Android APK update v{}", manifest.version);
        emit_progress(
            app,
            UpdateProgressPhase::Downloading,
            0,
            manifest.size,
            None,
        );

        let resp = match client.get(&manifest.url).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                let msg = format!("APK download failed with HTTP status {}", r.status());
                emit_progress(app, UpdateProgressPhase::Error, 0, None, Some(msg.clone()));
                return Err(msg);
            }
            Err(e) => {
                let msg = format!("APK download failed: {e}");
                emit_progress(app, UpdateProgressPhase::Error, 0, None, Some(msg.clone()));
                return Err(msg);
            }
        };

        let total_bytes = resp.content_length().or(manifest.size);
        let mut out_file = tokio::fs::File::create(&temp_apk)
            .await
            .map_err(|e| format!("Failed to create temp APK file: {e}"))?;

        let mut stream = resp.bytes_stream();
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_emitted_bytes: u64 = 0;
        let mut last_emitted_at = Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = match chunk_res {
                Ok(c) => c,
                Err(e) => {
                    drop(out_file);
                    let _ = tokio::fs::remove_file(&temp_apk).await;
                    let msg = format!("Failed while downloading APK: {e}");
                    emit_progress(
                        app,
                        UpdateProgressPhase::Error,
                        downloaded,
                        total_bytes,
                        Some(msg.clone()),
                    );
                    return Err(msg);
                }
            };

            hasher.update(&chunk);
            if let Err(e) = out_file.write_all(&chunk).await {
                drop(out_file);
                let _ = tokio::fs::remove_file(&temp_apk).await;
                let msg = format!("Failed writing APK to cache: {e}");
                emit_progress(
                    app,
                    UpdateProgressPhase::Error,
                    downloaded,
                    total_bytes,
                    Some(msg.clone()),
                );
                return Err(msg);
            }

            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if should_emit_progress(downloaded, last_emitted_bytes, last_emitted_at, total_bytes) {
                last_emitted_bytes = downloaded;
                last_emitted_at = Instant::now();
                emit_progress(
                    app,
                    UpdateProgressPhase::Downloading,
                    downloaded,
                    total_bytes,
                    None,
                );
            }
        }

        out_file
            .flush()
            .await
            .map_err(|e| format!("Failed flushing APK file: {e}"))?;
        drop(out_file);

        emit_progress(
            app,
            UpdateProgressPhase::Verifying,
            downloaded,
            total_bytes.or(Some(downloaded)),
            None,
        );

        let actual_sha = format_sha256_hex(&hasher.finalize());
        if actual_sha != manifest.sha256 {
            let _ = std::fs::remove_file(&temp_apk);
            let msg = "Downloaded APK failed SHA-256 integrity verification".to_string();
            log::error!(
                "{msg} (expected={}, actual={})",
                manifest.sha256,
                actual_sha
            );
            emit_progress(
                app,
                UpdateProgressPhase::Error,
                downloaded,
                total_bytes,
                Some(msg.clone()),
            );
            return Err(msg);
        }

        std::fs::rename(&temp_apk, &target_apk)
            .map_err(|e| format!("Failed to finalize cached APK: {e}"))?;

        let mut pending = state.pending.lock().await;
        if let Some(PendingUpdate::Android(entry)) = pending.as_mut() {
            entry.cached_apk_path = Some(target_apk.clone());
        }
    } else {
        log::info!(
            "Using verified cached APK for TwinLink v{}",
            manifest.version
        );
    }

    emit_progress(
        app,
        UpdateProgressPhase::Installing,
        manifest.size.unwrap_or(0),
        manifest.size,
        None,
    );

    match invoke_android_install_apk(&target_apk) {
        Ok(AndroidInstallStatus::Launched) => {
            emit_progress(app, UpdateProgressPhase::Completed, 0, None, None);
            Ok(InstallUpdateOutcome::InstallerLaunched)
        }
        Ok(AndroidInstallStatus::PermissionRequired) => {
            emit_progress(
                app,
                UpdateProgressPhase::PermissionRequired,
                0,
                None,
                Some(
                    "Allow installing unknown apps for TwinLink, then tap Install again."
                        .to_string(),
                ),
            );
            Ok(InstallUpdateOutcome::PermissionRequired)
        }
        Err(msg) => {
            log::error!("Android APK installer failed: {msg}");
            emit_progress(app, UpdateProgressPhase::Error, 0, None, Some(msg.clone()));
            Err(msg)
        }
    }
}

#[cfg(target_os = "android")]
fn cleanup_updates_dir(updates_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(updates_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let _ = std::fs::remove_file(entry.path());
    }
}

#[cfg(target_os = "android")]
enum AndroidInstallStatus {
    Launched,
    PermissionRequired,
}

#[cfg(target_os = "android")]
fn invoke_android_install_apk(apk_path: &Path) -> Result<AndroidInstallStatus, String> {
    use jni::objects::JObject;
    use jni::JavaVM;

    let apk_path_str = apk_path
        .to_str()
        .ok_or_else(|| "APK path is not valid UTF-8".to_string())?;

    let android_ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(android_ctx.vm().cast()) }
        .map_err(|e| format!("Failed to obtain JavaVM: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("Failed to attach JNI thread: {e}"))?;

    let context = unsafe { JObject::from_raw(android_ctx.context().cast()) };
    if context.is_null() {
        return Err("Android Context is null".to_string());
    }

    let result = call_bridge_install_apk(&mut env, &context, apk_path_str);
    if matches!(env.exception_check(), Ok(true)) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }

    let status_str = result?;
    match status_str.as_str() {
        "launched" => Ok(AndroidInstallStatus::Launched),
        "permission_required" => Ok(AndroidInstallStatus::PermissionRequired),
        other => Err(other.strip_prefix("error:").unwrap_or(other).to_string()),
    }
}

#[cfg(target_os = "android")]
fn call_bridge_install_apk(
    env: &mut jni::JNIEnv<'_>,
    context: &jni::objects::JObject<'_>,
    apk_path_str: &str,
) -> Result<String, String> {
    use jni::objects::{JClass, JString, JValue};

    let class_loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
        .map_err(|e| format!("getClassLoader failed: {e}"))?
        .l()
        .map_err(|e| format!("getClassLoader return value invalid: {e}"))?;

    let bridge_name = env
        .new_string("com.twinlink.app.AndroidHostBridge")
        .map_err(|e| format!("Failed to allocate bridge class name: {e}"))?;

    let class_obj = env
        .call_method(
            &class_loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&bridge_name)],
        )
        .map_err(|e| format!("loadClass(AndroidHostBridge) failed: {e}"))?
        .l()
        .map_err(|e| format!("loadClass return value invalid: {e}"))?;

    let bridge_class = JClass::from(class_obj);
    let path_jstr = env
        .new_string(apk_path_str)
        .map_err(|e| format!("Failed to allocate apk_path string: {e}"))?;

    let ret_obj = env
        .call_static_method(
            &bridge_class,
            "installApk",
            "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(context), JValue::Object(&path_jstr)],
        )
        .map_err(|e| format!("installApk call failed: {e}"))?
        .l()
        .map_err(|e| format!("installApk return value invalid: {e}"))?;

    if ret_obj.is_null() {
        return Err("AndroidHostBridge.installApk returned null".to_string());
    }
    let jstr = JString::from(ret_obj);
    let value: String = env
        .get_string(&jstr)
        .map_err(|e| format!("Failed reading installApk result: {e}"))?
        .into();
    Ok(value)
}

#[cfg(not(any(desktop, target_os = "android")))]
async fn install_platform_update(
    _app: &AppHandle,
    _state: &UpdaterState,
) -> Result<InstallUpdateOutcome, String> {
    Err("In-app updates are not supported on this platform".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_version("2.0.0", "2.0.1").unwrap());
        assert!(is_newer_version("2.0.0", "v2.1.0").unwrap());
        assert!(is_newer_version("2.0.0-alpha.1", "2.0.0").unwrap());
        assert!(!is_newer_version("2.0.0", "2.0.0").unwrap());
        assert!(!is_newer_version("2.1.0", "2.0.9").unwrap());
        assert!(is_newer_version("not-a-version", "2.0.0").is_err());
    }

    #[test]
    fn parses_valid_android_manifest_and_normalizes_fields() {
        let raw = r#"{
            "version": "v2.1.0",
            "notes": "  Bug fixes and improvements  ",
            "pub_date": "2026-12-16T12:00:00Z",
            "url": "https://github.com/TBG101/TwinLink/releases/download/v2.1.0/TwinLink_2.1.0_android-universal.apk",
            "sha256": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "size": 12345678
        }"#;

        let parsed = parse_android_manifest(raw).expect("manifest should parse");
        assert_eq!(parsed.version, "2.1.0");
        assert_eq!(parsed.notes.as_deref(), Some("Bug fixes and improvements"));
        assert_eq!(
            parsed.sha256,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
        assert_eq!(parsed.size, Some(12345678));
    }

    #[test]
    fn rejects_invalid_android_manifests() {
        let http_url = r#"{
            "version": "2.1.0",
            "url": "http://github.com/TBG101/TwinLink/releases/download/v2.1.0/app.apk",
            "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        }"#;
        assert!(parse_android_manifest(http_url).is_err());

        let bad_sha = r#"{
            "version": "2.1.0",
            "url": "https://github.com/TBG101/TwinLink/releases/download/v2.1.0/app.apk",
            "sha256": "not-hex"
        }"#;
        assert!(parse_android_manifest(bad_sha).is_err());

        let bad_version = r#"{
            "version": "latest",
            "url": "https://github.com/TBG101/TwinLink/releases/download/v2.1.0/app.apk",
            "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        }"#;
        assert!(parse_android_manifest(bad_version).is_err());

        assert!(parse_android_manifest("{not json").is_err());
    }

    #[test]
    fn verifies_file_sha256_match_and_mismatch() {
        let dir = std::env::temp_dir().join(format!("twinlink_updater_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("payload.bin");
        fs::write(&file_path, b"twinlink-apk-bytes").unwrap();

        let expected = format_sha256_hex(&Sha256::digest(b"twinlink-apk-bytes"));
        assert!(verify_file_sha256(&file_path, &expected).unwrap());
        assert!(verify_file_sha256(&file_path, &expected.to_ascii_uppercase()).unwrap());

        let wrong = "0".repeat(64);
        assert!(!verify_file_sha256(&file_path, &wrong).unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serializes_ipc_payloads_with_camel_case_fields() {
        let available = serde_json::to_value(UpdateCheckResult::Available {
            version: "2.1.0".to_string(),
            current_version: "2.0.0".to_string(),
            notes: Some("Release notes".to_string()),
            pub_date: Some("2026-12-16T00:00:00Z".to_string()),
            download_size: Some(42),
        })
        .unwrap();
        assert_eq!(available["status"], "available");
        assert_eq!(available["currentVersion"], "2.0.0");
        assert_eq!(available["pubDate"], "2026-12-16T00:00:00Z");
        assert_eq!(available["downloadSize"], 42);

        let progress = serde_json::to_value(UpdateProgressEvent {
            phase: UpdateProgressPhase::PermissionRequired,
            downloaded_bytes: 100,
            total_bytes: Some(200),
            message: None,
        })
        .unwrap();
        assert_eq!(progress["phase"], "permissionRequired");
        assert_eq!(progress["downloadedBytes"], 100);
        assert_eq!(progress["totalBytes"], 200);

        let outcome = serde_json::to_value(InstallUpdateOutcome::PermissionRequired).unwrap();
        assert_eq!(outcome["outcome"], "permissionRequired");
    }
}
