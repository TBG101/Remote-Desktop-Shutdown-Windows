use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

use crate::host::transfer::session::{
    PrepareUploadRequest, SessionStore, TransferError, ValidatedUpload,
};

pub const DEFAULT_TRANSFER_PORT: u16 = 8889;
const MAX_PREPARE_BODY_BYTES: usize = 1024 * 1024; // 1 MB
const STREAM_CHUNK_SIZE: usize = 64 * 1024; // 64 KB

pub fn bind_server() -> io::Result<(Server, u16)> {
    let server = match Server::http(("0.0.0.0", DEFAULT_TRANSFER_PORT)) {
        Ok(s) => s,
        Err(_) => Server::http(("0.0.0.0", 0)).map_err(io::Error::other)?,
    };

    let port = server
        .server_addr()
        .to_ip()
        .map(|addr| addr.port())
        .unwrap_or(DEFAULT_TRANSFER_PORT);

    Ok((server, port))
}

pub fn run_server(server: Server, dest_dir: PathBuf) {
    let _ = fs::create_dir_all(&dest_dir);

    let store = Arc::new(SessionStore::new());

    for request in server.incoming_requests() {
        let store = Arc::clone(&store);
        let dest_dir = dest_dir.clone();

        thread::spawn(move || {
            handle_request(request, &store, &dest_dir);
        });
    }
}

fn handle_request(request: Request, store: &SessionStore, dest_dir: &PathBuf) {
    let url = request.url().to_string();
    let (path, query_str) = match url.split_once('?') {
        Some((p, q)) => (p, q),
        None => (url.as_str(), ""),
    };

    if request.method() != &Method::Post {
        let _ = request.respond(Response::from_string("Method Not Allowed").with_status_code(405));
        return;
    }

    match path {
        "/api/transfer/prepare-upload" => handle_prepare_upload(request, store, dest_dir),
        "/api/transfer/upload" => {
            let params = parse_query(query_str);
            handle_upload(request, store, &params);
        }
        "/api/transfer/cancel" => {
            let params = parse_query(query_str);
            handle_cancel(request, store, &params);
        }
        _ => {
            let _ = request.respond(Response::from_string("Not Found").with_status_code(404));
        }
    }
}

fn handle_prepare_upload(mut request: Request, store: &SessionStore, dest_dir: &PathBuf) {
    let _ = fs::create_dir_all(dest_dir);

    let mut body = Vec::new();
    let mut limited = request.as_reader().take((MAX_PREPARE_BODY_BYTES + 1) as u64);
    if limited.read_to_end(&mut body).is_err() || body.len() > MAX_PREPARE_BODY_BYTES {
        let _ = request.respond(Response::from_string("Invalid request body").with_status_code(400));
        return;
    }

    let parsed: PrepareUploadRequest = match serde_json::from_slice(&body) {
        Ok(req) => req,
        Err(_) => {
            let _ = request.respond(Response::from_string("Invalid JSON").with_status_code(400));
            return;
        }
    };

    if parsed.files.is_empty() {
        let _ = request.respond(Response::from_string("No files specified").with_status_code(400));
        return;
    }

    let response_payload = store.create_session(dest_dir, parsed);
    let json = match serde_json::to_string(&response_payload) {
        Ok(j) => j,
        Err(_) => {
            let _ = request.respond(Response::from_string("Serialization error").with_status_code(500));
            return;
        }
    };

    let header = Header::from_bytes("Content-Type", "application/json").unwrap();
    let _ = request.respond(Response::from_string(json).with_header(header));
}

fn handle_upload(
    mut request: Request,
    store: &SessionStore,
    params: &HashMap<String, String>,
) {
    let (Some(session_id), Some(file_id), Some(token)) = (
        params.get("sessionId"),
        params.get("fileId"),
        params.get("token"),
    ) else {
        let _ = request.respond(Response::from_string("Missing parameters").with_status_code(400));
        return;
    };

    let ValidatedUpload {
        session,
        temp_path,
        final_path,
        safe_name,
        file_type,
        size: _expected_size,
    } = match store.validate_and_get_file(session_id, file_id, token) {
        Ok(v) => v,
        Err(TransferError::SessionNotFound | TransferError::FileNotFound) => {
            let _ = request.respond(Response::from_string("Not Found").with_status_code(404));
            return;
        }
        Err(TransferError::InvalidToken) => {
            let _ = request.respond(Response::from_string("Forbidden").with_status_code(403));
            return;
        }
        Err(TransferError::SessionCanceled) => {
            let _ = request.respond(Response::from_string("Canceled").with_status_code(409));
            return;
        }
        Err(TransferError::AlreadyCompleted) => {
            let _ = request.respond(Response::from_string("Already uploaded").with_status_code(409));
            return;
        }
    };

    let file = match File::create(&temp_path) {
        Ok(f) => f,
        Err(_) => {
            let _ = request.respond(Response::from_string("Failed to create file").with_status_code(500));
            return;
        }
    };

    let mut writer = BufWriter::with_capacity(STREAM_CHUNK_SIZE, file);
    let reader = request.as_reader();
    let mut buffer = vec![0u8; STREAM_CHUNK_SIZE];

    loop {
        if session.is_canceled() {
            drop(writer);
            let _ = fs::remove_file(&temp_path);
            let _ = request.respond(Response::from_string("Canceled").with_status_code(409));
            return;
        }

        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if writer.write_all(&buffer[..n]).is_err() {
                    drop(writer);
                    let _ = fs::remove_file(&temp_path);
                    let _ = request.respond(Response::from_string("Write failed").with_status_code(500));
                    return;
                }
            }
            Err(_) => {
                drop(writer);
                let _ = fs::remove_file(&temp_path);
                let _ = request.respond(Response::from_string("Read failed").with_status_code(400));
                return;
            }
        }
    }

    if writer.flush().is_err() {
        drop(writer);
        let _ = fs::remove_file(&temp_path);
        let _ = request.respond(Response::from_string("Flush failed").with_status_code(500));
        return;
    }
    drop(writer);

    if session.is_canceled() {
        let _ = fs::remove_file(&temp_path);
        let _ = request.respond(Response::from_string("Canceled").with_status_code(409));
        return;
    }

    if finalize_upload(&temp_path, &final_path, &safe_name, file_type.as_deref()).is_err() {
        let _ = fs::remove_file(&temp_path);
        let _ = request.respond(Response::from_string("Finalize failed").with_status_code(500));
        return;
    }

    store.mark_completed(session_id, file_id);
    let _ = request.respond(Response::empty(StatusCode(200)));
}

fn finalize_upload(
    temp_path: &Path,
    final_path: &Path,
    safe_name: &str,
    file_type: Option<&str>,
) -> io::Result<()> {
    #[cfg(target_os = "android")]
    {
        match crate::host::transfer::android_store::publish_to_public_downloads(
            temp_path,
            safe_name,
            file_type,
        ) {
            Ok(()) => {
                let _ = fs::remove_file(temp_path);
                return Ok(());
            }
            Err(err) => {
                eprintln!(
                    "Failed to publish to Android public Downloads ({err}); falling back to app downloads"
                );
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    let _ = (safe_name, file_type);

    fs::rename(temp_path, final_path)
}

fn handle_cancel(
    request: Request,
    store: &SessionStore,
    params: &HashMap<String, String>,
) {
    let Some(session_id) = params.get("sessionId") else {
        let _ = request.respond(Response::from_string("Missing sessionId").with_status_code(400));
        return;
    };

    if store.cancel_session(session_id) {
        let _ = request.respond(Response::empty(StatusCode(200)));
    } else {
        let _ = request.respond(Response::from_string("Session not found").with_status_code(404));
    }
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(k.to_string(), v.to_string());
        }
    }
    map
}
