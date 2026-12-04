use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use crate::client::models::{RdeskHost, TransferProgress, TransferStatus};

const STREAM_CHUNK_SIZE: usize = 64 * 1024;
const PROGRESS_THROTTLE: Duration = Duration::from_millis(32);

pub struct TransferState {
    client: reqwest::Client,
    canceled: Arc<AtomicBool>,
    active_session: Mutex<Option<ActiveSession>>,
}

#[derive(Clone)]
struct ActiveSession {
    address: String,
    port: u16,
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
    size: u64,
}

impl TransferState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            canceled: Arc::new(AtomicBool::new(false)),
            active_session: Mutex::new(None),
        }
    }

    fn set_active_session(&self, session: Option<ActiveSession>) {
        if let Ok(mut guard) = self.active_session.lock() {
            *guard = session;
        }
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

#[tauri::command]
pub async fn send_files(
    app: AppHandle,
    host: RdeskHost,
    paths: Vec<String>,
    state: State<'_, TransferState>,
) -> Result<(), String> {
    let transfer_port = host
        .transfer_port
        .ok_or_else(|| "Host does not advertise a transfer port".to_string())?;
    if paths.is_empty() {
        return Ok(());
    }

    state.canceled.store(false, Ordering::SeqCst);
    state.set_active_session(None);

    let mut files = Vec::with_capacity(paths.len());
    let mut total_bytes: u64 = 0;

    let mut open_opts = OpenOptions::new();
    open_opts.read(true);

    for (idx, raw_path) in paths.into_iter().enumerate() {
        let file_path = FilePath::from_str(&raw_path)
            .map_err(|e| format!("Invalid path '{raw_path}': {e}"))?;
        let std_file = app
            .fs()
            .open(file_path, open_opts.clone())
            .map_err(|e| format!("Cannot open '{raw_path}': {e}"))?;
        let size = std_file
            .metadata()
            .map_err(|e| format!("Cannot read metadata for '{raw_path}': {e}"))?
            .len();

        total_bytes += size;
        files.push(OpenedFile {
            id: format!("file_{idx}"),
            file: std_file,
            name: file_name_from_raw_path(&raw_path),
            size,
        });
    }

    let total_files = files.len();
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
            },
        );
        by_id.insert(f.id.clone(), f);
    }

    let prepare_url = format!(
        "http://{}:{}/api/transfer/prepare-upload",
        host.address, transfer_port
    );

    let prepare_res = match state
        .client
        .post(&prepare_url)
        .json(&PrepareRequestOwned {
            files: owned_entries,
        })
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            let msg = format!("Prepare request failed: {err}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            return Err(msg);
        }
    };

    if !prepare_res.status().is_success() {
        let status = prepare_res.status();
        let body = prepare_res.text().await.unwrap_or_default();
        let msg = format!("Prepare failed ({status}): {body}");
        emit_error(&app, total_files, 0, total_bytes, &msg);
        return Err(msg);
    }

    let prepared: PrepareResponse = match prepare_res.json().await {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("Invalid prepare response: {err}");
            emit_error(&app, total_files, 0, total_bytes, &msg);
            return Err(msg);
        }
    };

    let session_id = prepared.session_id.clone();
    state.set_active_session(Some(ActiveSession {
        address: host.address.clone(),
        port: transfer_port,
        session_id: session_id.clone(),
    }));

    let mut completed_files = 0usize;
    let total_sent = Arc::new(std::sync::atomic::AtomicU64::new(0));

    for (file_id, token) in prepared.files {
        if state.canceled.load(Ordering::SeqCst) {
            emit_canceled(
                &app,
                total_files,
                completed_files,
                "",
                total_sent.load(Ordering::Relaxed),
                total_bytes,
            );
            state.set_active_session(None);
            return Ok(());
        }

        let Some(local) = by_id.remove(&file_id) else {
            continue;
        };

        let file = File::from_std(local.file);
        let (tx, rx) = mpsc::channel::<io::Result<Bytes>>(4);
        let canceled_flag = Arc::clone(&state.canceled);
        let sent_counter = Arc::clone(&total_sent);
        let app_clone = app.clone();
        let file_name = local.name.clone();

        tokio::spawn(async move {
            let mut reader = file;
            let mut buf = vec![0u8; STREAM_CHUNK_SIZE];
            let mut last_emit = Instant::now() - PROGRESS_THROTTLE;

            loop {
                if canceled_flag.load(Ordering::SeqCst) {
                    let _ = tx
                        .send(Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "Transfer canceled",
                        )))
                        .await;
                    break;
                }

                match reader.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        let bytes = Bytes::copy_from_slice(&buf[..n]);
                        if tx.send(Ok(bytes)).await.is_err() {
                            break;
                        }
                        let new_sent = sent_counter.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
                        if last_emit.elapsed() >= PROGRESS_THROTTLE {
                            last_emit = Instant::now();
                            emit_progress(
                                &app_clone,
                                TransferProgress {
                                    status: TransferStatus::Uploading,
                                    total_files,
                                    completed_files,
                                    current_file_name: file_name.clone(),
                                    bytes_sent: new_sent,
                                    total_bytes,
                                    error_message: None,
                                },
                            );
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Err(err)).await;
                        break;
                    }
                }
            }
        });

        let upload_res = state
            .client
            .post(format!(
                "http://{}:{}/api/transfer/upload",
                host.address, transfer_port
            ))
            .query(&[
                ("sessionId", session_id.as_str()),
                ("fileId", file_id.as_str()),
                ("token", token.as_str()),
            ])
            .header(CONTENT_TYPE, "application/octet-stream")
            .header(CONTENT_LENGTH, local.size)
            .body(reqwest::Body::wrap_stream(ReceiverStream::new(rx)))
            .send()
            .await;

        if state.canceled.load(Ordering::SeqCst) {
            emit_canceled(
                &app,
                total_files,
                completed_files,
                &local.name,
                total_sent.load(Ordering::Relaxed),
                total_bytes,
            );
            state.set_active_session(None);
            return Ok(());
        }

        let res = match upload_res {
            Ok(r) => r,
            Err(err) => {
                let msg = format!("Upload failed for '{}': {err}", local.name);
                emit_error(&app, total_files, total_sent.load(Ordering::Relaxed), total_bytes, &msg);
                state.set_active_session(None);
                return Err(msg);
            }
        };

        if !res.status().is_success() {
            let msg = format!("Upload failed ({}) for '{}'", res.status(), local.name);
            emit_error(&app, total_files, total_sent.load(Ordering::Relaxed), total_bytes, &msg);
            state.set_active_session(None);
            return Err(msg);
        }

        completed_files += 1;
    }

    state.set_active_session(None);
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
    state.canceled.store(true, Ordering::SeqCst);

    let session = state
        .active_session
        .lock()
        .ok()
        .and_then(|g| g.clone());

    if let Some(s) = session {
        let _ = state
            .client
            .post(format!(
                "http://{}:{}/api/transfer/cancel",
                s.address, s.port
            ))
            .query(&[("sessionId", s.session_id.as_str())])
            .send()
            .await;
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
