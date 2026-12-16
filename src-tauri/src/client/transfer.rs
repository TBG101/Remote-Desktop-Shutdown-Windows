use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::{Buf, Bytes};
use http::{Method, Request};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio::sync::Mutex;

use crate::client::models::{TransferProgress, TransferStatus, TwinLinkHost};
use crate::identity::IdentityState;
use crate::tls::{connect_quic, ALPN_H3};

const STREAM_CHUNK_SIZE: usize = 64 * 1024;
const PROGRESS_THROTTLE: Duration = Duration::from_millis(32);

type H3SendRequest = h3::client::SendRequest<h3_quinn::OpenStreams, Bytes>;

pub struct TransferState {
    canceled: Arc<AtomicBool>,
    active_session: Mutex<Option<ActiveSession>>,
}

#[derive(Clone)]
struct ActiveSession {
    send_request: H3SendRequest,
    session_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrepareRequestOwned {
    files: HashMap<String, PrepareFileEntryOwned>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrepareFileEntryOwned {
    id: String,
    file_name: String,
    size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_type: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrepareResponse {
    session_id: String,
    files: HashMap<String, String>,
}

struct OpenedFile {
    id: String,
    file: std::fs::File,
    name: String,
    file_type: Option<String>,
    size: u64,
}

impl TransferState {
    pub fn new() -> Self {
        Self {
            canceled: Arc::new(AtomicBool::new(false)),
            active_session: Mutex::new(None),
        }
    }

    async fn set_active_session(&self, session: Option<ActiveSession>) {
        let mut guard = self.active_session.lock().await;
        *guard = session;
    }
}

fn emit_progress(app: &AppHandle, progress: TransferProgress) {
    let _ = app.emit("transfer-progress", progress);
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn file_name_from_raw_path(raw: &str) -> String {
    let decoded = if raw.starts_with("content://") || raw.starts_with("file://") {
        percent_decode(raw)
    } else {
        raw.to_string()
    };

    if let Some(last) = decoded
        .rsplit(['/', '\\', ':'])
        .find(|segment| !segment.is_empty())
    {
        return last.to_string();
    }

    Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("file")
        .to_string()
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn apply_extension_if_missing(name: String, ext: Option<&str>) -> String {
    if Path::new(&name).extension().is_some() {
        return name;
    }
    let Some(ext) = ext
        .map(|e| e.trim().trim_start_matches('.'))
        .filter(|e| !e.is_empty())
    else {
        return name;
    };
    format!("{name}.{ext}")
}

fn resolve_file_metadata(raw: &str) -> (String, Option<String>) {
    #[cfg(target_os = "android")]
    if raw.starts_with("content://") {
        if let Some(meta) = crate::client::android_uri::resolve_content_uri_metadata(raw) {
            let base = meta
                .display_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| file_name_from_raw_path(raw));
            let name = apply_extension_if_missing(base, meta.extension.as_deref());
            return (name, meta.mime_type);
        }
    }

    (file_name_from_raw_path(raw), None)
}

async fn read_h3_response_body(
    stream: &mut h3::client::RequestStream<h3_quinn::BidiStream<Bytes>, Bytes>,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    while let Some(mut chunk) = stream
        .recv_data()
        .await
        .map_err(|e| format!("Failed reading HTTP/3 response body: {e}"))?
    {
        while chunk.has_remaining() {
            let bytes = chunk.chunk();
            out.extend_from_slice(bytes);
            let len = bytes.len();
            chunk.advance(len);
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn send_files(
    app: AppHandle,
    host: TwinLinkHost,
    paths: Vec<String>,
    state: State<'_, TransferState>,
    identity: State<'_, IdentityState>,
) -> Result<(), String> {
    let transfer_port = host.transfer_port.unwrap_or(host.port);
    if paths.is_empty() {
        return Ok(());
    }

    let ip: IpAddr = host
        .address
        .parse()
        .map_err(|e| format!("Invalid host address '{}': {e}", host.address))?;

    state.canceled.store(false, Ordering::SeqCst);
    state.set_active_session(None).await;

    let mut files = Vec::with_capacity(paths.len());
    let mut total_bytes: u64 = 0;

    let mut open_opts = OpenOptions::new();
    open_opts.read(true);

    for (idx, raw_path) in paths.into_iter().enumerate() {
        let file_path = FilePath::from_str(&raw_path).map_err(|e| {
            log::warn!("Invalid file path '{raw_path}': {e}");
            format!("Invalid path '{raw_path}': {e}")
        })?;
        let std_file = app.fs().open(file_path, open_opts.clone()).map_err(|e| {
            log::warn!("Cannot open file '{raw_path}' for upload: {e}");
            format!("Cannot open '{raw_path}': {e}")
        })?;
        let size = std_file
            .metadata()
            .map_err(|e| {
                log::warn!("Cannot read metadata for '{raw_path}': {e}");
                format!("Cannot read metadata for '{raw_path}': {e}")
            })?
            .len();

        let (name, file_type) = resolve_file_metadata(&raw_path);
        total_bytes += size;
        files.push(OpenedFile {
            id: format!("file_{idx}"),
            file: std_file,
            name,
            file_type,
            size,
        });
    }

    let total_files = files.len();
    let transfer_started = Instant::now();
    let fp_short = host
        .fingerprint
        .as_deref()
        .map(crate::logging::short_fp)
        .unwrap_or_else(|| "none".to_string());
    log::info!(
        "Starting upload to '{}' ({ip}:{transfer_port}, fp={fp_short}): {total_files} file(s), {total_bytes} bytes",
        host.name
    );
    emit_progress(
        &app,
        TransferProgress {
            status: TransferStatus::Preparing,
            total_files,
            completed_files: 0,
            current_file_name: files.first().map(|f| f.name.clone()).unwrap_or_default(),
            bytes_sent: 0,
            total_bytes,
            error_message: None,
        },
    );

    let mut by_id = HashMap::with_capacity(total_files);
    let mut owned_entries: HashMap<String, PrepareFileEntryOwned> =
        HashMap::with_capacity(total_files);
    for f in files {
        owned_entries.insert(
            f.id.clone(),
            PrepareFileEntryOwned {
                id: f.id.clone(),
                file_name: f.name.clone(),
                size: f.size,
                file_type: f.file_type.clone(),
            },
        );
        by_id.insert(f.id.clone(), f);
    }

    let (client_ep, conn) = match connect_quic(
        ip,
        transfer_port,
        identity.identity(),
        host.fingerprint.as_deref(),
        ALPN_H3,
    )
    .await
    {
        Ok(pair) => pair,
        Err(err) => {
            let msg = format!("Connection failed: {err}");
            log::error!("Upload connection failed to {ip}:{transfer_port}: {err}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            return Err(msg);
        }
    };

    let (mut driver, mut send_request) =
        match h3::client::new(h3_quinn::Connection::new(conn.clone())).await {
            Ok(pair) => pair,
            Err(err) => {
                let msg = format!("HTTP/3 setup failed: {err}");
                log::error!("Upload HTTP/3 setup failed: {err}");
                emit_error(&app, total_files, 0, total_bytes, &msg);
                conn.close(0u32.into(), b"h3-init-failed");
                return Err(msg);
            }
        };

    let driver_task = tokio::spawn(async move {
        let _ = std::future::poll_fn(|cx| driver.poll_close(cx)).await;
    });

    let prepare_body = match serde_json::to_vec(&PrepareRequestOwned {
        files: owned_entries,
    }) {
        Ok(b) => b,
        Err(err) => {
            let msg = format!("Failed to serialize prepare request: {err}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            conn.close(0u32.into(), b"serialize-error");
            driver_task.abort();
            return Err(msg);
        }
    };

    let prepare_req = Request::builder()
        .method(Method::POST)
        .uri("https://twinlink/api/transfer/prepare-upload")
        .header("content-type", "application/json")
        .body(())
        .map_err(|e| format!("Invalid prepare URI: {e}"))?;

    let mut prepare_stream = match send_request.send_request(prepare_req).await {
        Ok(s) => s,
        Err(err) => {
            let msg = format!("Prepare request failed: {err}");
            log::error!("{msg}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            conn.close(0u32.into(), b"prepare-failed");
            driver_task.abort();
            return Err(msg);
        }
    };

    if let Err(err) = prepare_stream.send_data(Bytes::from(prepare_body)).await {
        let msg = format!("Prepare send failed: {err}");
        log::error!("{msg}");
        emit_error(&app, total_files, 0, total_bytes, &msg);
        conn.close(0u32.into(), b"prepare-send-failed");
        driver_task.abort();
        return Err(msg);
    }
    if let Err(err) = prepare_stream.finish().await {
        let msg = format!("Prepare finish failed: {err}");
        log::error!("{msg}");
        emit_error(&app, total_files, 0, total_bytes, &msg);
        conn.close(0u32.into(), b"prepare-finish-failed");
        driver_task.abort();
        return Err(msg);
    }

    let prepare_res = match prepare_stream.recv_response().await {
        Ok(r) => r,
        Err(err) => {
            let msg = format!("Prepare response failed: {err}");
            log::error!("{msg}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            conn.close(0u32.into(), b"prepare-recv-failed");
            driver_task.abort();
            return Err(msg);
        }
    };

    let prepare_bytes = match read_h3_response_body(&mut prepare_stream).await {
        Ok(b) => b,
        Err(err) => {
            log::error!("Prepare response body failed: {err}");
            emit_error(&app, total_files, 0, total_bytes, &err);
            conn.close(0u32.into(), b"prepare-body-failed");
            driver_task.abort();
            return Err(err);
        }
    };

    if !prepare_res.status().is_success() {
        let status = prepare_res.status();
        let body = String::from_utf8_lossy(&prepare_bytes);
        let msg = format!("Prepare failed ({status}): {body}");
        log::error!("{msg}");
        emit_error(&app, total_files, 0, total_bytes, &msg);
        conn.close(0u32.into(), b"prepare-status-error");
        driver_task.abort();
        return Err(msg);
    }

    let prepared: PrepareResponse = match serde_json::from_slice(&prepare_bytes) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("Invalid prepare response: {err}");
            log::error!("{msg}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            conn.close(0u32.into(), b"prepare-json-error");
            driver_task.abort();
            return Err(msg);
        }
    };

    let session_id = prepared.session_id.clone();
    log::info!(
        "Upload session prepared (session_id={session_id}, files={})",
        prepared.files.len()
    );
    state
        .set_active_session(Some(ActiveSession {
            send_request: send_request.clone(),
            session_id: session_id.clone(),
        }))
        .await;

    let mut completed_files = 0usize;
    let mut total_sent: u64 = 0;

    for (file_id, token) in prepared.files {
        if state.canceled.load(Ordering::SeqCst) {
            log::info!("Upload session {session_id} canceled before next file");
            emit_canceled(
                &app,
                total_files,
                completed_files,
                "",
                total_sent,
                total_bytes,
            );
            state.set_active_session(None).await;
            conn.close(0u32.into(), b"canceled");
            driver_task.abort();
            drop(client_ep);
            return Ok(());
        }

        let Some(local) = by_id.remove(&file_id) else {
            continue;
        };

        let upload_uri = format!(
            "https://twinlink/api/transfer/upload?sessionId={session_id}&fileId={file_id}&token={token}"
        );
        let upload_req = match Request::builder()
            .method(Method::POST)
            .uri(upload_uri)
            .header("content-type", "application/octet-stream")
            .header("content-length", local.size)
            .body(())
        {
            Ok(r) => r,
            Err(err) => {
                let msg = format!("Invalid upload URI for '{}': {err}", local.name);
                emit_error(&app, total_files, total_sent, total_bytes, &msg);
                state.set_active_session(None).await;
                conn.close(0u32.into(), b"upload-uri-error");
                driver_task.abort();
                return Err(msg);
            }
        };

        let mut upload_stream = match send_request.send_request(upload_req).await {
            Ok(s) => s,
            Err(err) => {
                let msg = format!("Upload failed for '{}': {err}", local.name);
                log::error!("{msg}");
                emit_error(&app, total_files, total_sent, total_bytes, &msg);
                state.set_active_session(None).await;
                conn.close(0u32.into(), b"upload-start-failed");
                driver_task.abort();
                return Err(msg);
            }
        };

        let mut reader = File::from_std(local.file);
        let mut buf = vec![0u8; STREAM_CHUNK_SIZE];
        let mut last_emit = Instant::now() - PROGRESS_THROTTLE;

        loop {
            if state.canceled.load(Ordering::SeqCst) {
                log::info!(
                    "Upload session {session_id} canceled during '{}'",
                    local.name
                );
                emit_canceled(
                    &app,
                    total_files,
                    completed_files,
                    &local.name,
                    total_sent,
                    total_bytes,
                );
                state.set_active_session(None).await;
                conn.close(0u32.into(), b"canceled");
                driver_task.abort();
                drop(client_ep);
                return Ok(());
            }

            match reader.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(err) = upload_stream
                        .send_data(Bytes::copy_from_slice(&buf[..n]))
                        .await
                    {
                        if state.canceled.load(Ordering::SeqCst) {
                            log::info!(
                                "Upload session {session_id} canceled while sending '{}'",
                                local.name
                            );
                            emit_canceled(
                                &app,
                                total_files,
                                completed_files,
                                &local.name,
                                total_sent,
                                total_bytes,
                            );
                            state.set_active_session(None).await;
                            conn.close(0u32.into(), b"canceled");
                            driver_task.abort();
                            drop(client_ep);
                            return Ok(());
                        }
                        let msg = format!("Upload failed for '{}': {err}", local.name);
                        log::error!("{msg}");
                        emit_error(&app, total_files, total_sent, total_bytes, &msg);
                        state.set_active_session(None).await;
                        conn.close(0u32.into(), b"upload-write-failed");
                        driver_task.abort();
                        return Err(msg);
                    }

                    total_sent += n as u64;
                    if last_emit.elapsed() >= PROGRESS_THROTTLE {
                        last_emit = Instant::now();
                        emit_progress(
                            &app,
                            TransferProgress {
                                status: TransferStatus::Uploading,
                                total_files,
                                completed_files,
                                current_file_name: local.name.clone(),
                                bytes_sent: total_sent,
                                total_bytes,
                                error_message: None,
                            },
                        );
                    }
                }
                Err(err) => {
                    let msg = format!("Read failed for '{}': {err}", local.name);
                    log::error!("{msg}");
                    emit_error(&app, total_files, total_sent, total_bytes, &msg);
                    state.set_active_session(None).await;
                    conn.close(0u32.into(), b"file-read-failed");
                    driver_task.abort();
                    return Err(msg);
                }
            }
        }

        if let Err(err) = upload_stream.finish().await {
            let msg = format!("Upload finish failed for '{}': {err}", local.name);
            log::error!("{msg}");
            emit_error(&app, total_files, total_sent, total_bytes, &msg);
            state.set_active_session(None).await;
            conn.close(0u32.into(), b"upload-finish-failed");
            driver_task.abort();
            return Err(msg);
        }

        let res = match upload_stream.recv_response().await {
            Ok(r) => r,
            Err(err) => {
                if state.canceled.load(Ordering::SeqCst) {
                    log::info!(
                        "Upload session {session_id} canceled awaiting response for '{}'",
                        local.name
                    );
                    emit_canceled(
                        &app,
                        total_files,
                        completed_files,
                        &local.name,
                        total_sent,
                        total_bytes,
                    );
                    state.set_active_session(None).await;
                    conn.close(0u32.into(), b"canceled");
                    driver_task.abort();
                    drop(client_ep);
                    return Ok(());
                }
                let msg = format!("Upload failed for '{}': {err}", local.name);
                log::error!("{msg}");
                emit_error(&app, total_files, total_sent, total_bytes, &msg);
                state.set_active_session(None).await;
                conn.close(0u32.into(), b"upload-resp-failed");
                driver_task.abort();
                return Err(msg);
            }
        };

        if !res.status().is_success() {
            let msg = format!("Upload failed ({}) for '{}'", res.status(), local.name);
            log::error!("{msg}");
            emit_error(&app, total_files, total_sent, total_bytes, &msg);
            state.set_active_session(None).await;
            conn.close(0u32.into(), b"upload-status-error");
            driver_task.abort();
            return Err(msg);
        }

        log::info!("Uploaded '{}' ({} bytes)", local.name, local.size);
        completed_files += 1;
    }

    let elapsed_ms = transfer_started.elapsed().as_millis();
    log::info!(
        "Upload session {session_id} completed: {completed_files} file(s), {total_bytes} bytes in {elapsed_ms} ms"
    );

    state.set_active_session(None).await;
    conn.close(0u32.into(), b"done");
    driver_task.abort();
    drop(client_ep);

    emit_progress(
        &app,
        TransferProgress {
            status: TransferStatus::Completed,
            total_files,
            completed_files,
            current_file_name: String::new(),
            bytes_sent: total_bytes,
            total_bytes,
            error_message: None,
        },
    );

    Ok(())
}

#[tauri::command]
pub async fn cancel_transfer(state: State<'_, TransferState>) -> Result<(), String> {
    log::info!("Transfer cancellation requested by user");
    state.canceled.store(true, Ordering::SeqCst);

    let session = state.active_session.lock().await.clone();

    if let Some(mut s) = session {
        let uri = format!(
            "https://twinlink/api/transfer/cancel?sessionId={}",
            s.session_id
        );
        if let Ok(req) = Request::builder().method(Method::POST).uri(uri).body(()) {
            if let Ok(mut stream) = s.send_request.send_request(req).await {
                let _ = stream.finish().await;
                let _ = stream.recv_response().await;
            }
        }
    }

    Ok(())
}

fn emit_canceled(
    app: &AppHandle,
    total_files: usize,
    completed_files: usize,
    current_file_name: &str,
    bytes_sent: u64,
    total_bytes: u64,
) {
    emit_progress(
        app,
        TransferProgress {
            status: TransferStatus::Canceled,
            total_files,
            completed_files,
            current_file_name: current_file_name.to_string(),
            bytes_sent,
            total_bytes,
            error_message: None,
        },
    );
}

fn emit_error(
    app: &AppHandle,
    total_files: usize,
    bytes_sent: u64,
    total_bytes: u64,
    message: &str,
) {
    emit_progress(
        app,
        TransferProgress {
            status: TransferStatus::Error,
            total_files,
            completed_files: 0,
            current_file_name: String::new(),
            bytes_sent,
            total_bytes,
            error_message: Some(message.to_string()),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::{apply_extension_if_missing, file_name_from_raw_path};

    #[test]
    fn appends_extension_only_when_missing() {
        assert_eq!(
            apply_extension_if_missing("1000019524".to_string(), Some("pdf")),
            "1000019524.pdf"
        );
        assert_eq!(
            apply_extension_if_missing("1000019524".to_string(), Some(".jpg")),
            "1000019524.jpg"
        );
        assert_eq!(
            apply_extension_if_missing("report.pdf".to_string(), Some("bin")),
            "report.pdf"
        );
        assert_eq!(
            apply_extension_if_missing("1000019524".to_string(), None),
            "1000019524"
        );
        assert_eq!(
            apply_extension_if_missing("1000019524".to_string(), Some("   ")),
            "1000019524"
        );
    }

    #[test]
    fn extracts_and_decodes_raw_paths() {
        assert_eq!(
            file_name_from_raw_path(
                "content://com.android.providers.media.documents/document/document%3A1000019524"
            ),
            "1000019524"
        );
        assert_eq!(
            file_name_from_raw_path("file:///storage/emulated/0/My%20File.pdf"),
            "My File.pdf"
        );
        assert_eq!(
            file_name_from_raw_path(r"C:\Users\zied\Downloads\hello.txt"),
            "hello.txt"
        );
    }
}
