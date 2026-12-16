use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bytes::{Buf, Bytes};
use h3::server::RequestStream;
use http::{Method, Request, Response, StatusCode};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncWriteExt, BufWriter};

use crate::host::transfer::history::{DownloadHistoryEntry, DownloadHistoryStore};
use crate::host::transfer::session::{
    PrepareUploadRequest, SessionStore, TransferError, ValidatedUpload,
};
use crate::settings::SettingsStore;

const MAX_PREPARE_BODY_BYTES: usize = 1024 * 1024; // 1 MB
const STREAM_CHUNK_SIZE: usize = 64 * 1024; // 64 KB

type H3Stream = RequestStream<h3_quinn::BidiStream<Bytes>, Bytes>;

#[derive(Clone)]
struct PeerInfo {
    address: String,
    fingerprint: Option<String>,
}

#[derive(Clone)]
struct TransferContext {
    store: Arc<SessionStore>,
    default_dest_dir: PathBuf,
    history: Arc<DownloadHistoryStore>,
    settings: Arc<SettingsStore>,
    app_handle: Option<AppHandle>,
}

fn extract_peer_info(conn: &quinn::Connection) -> PeerInfo {
    let address = conn.remote_address().ip().to_string();
    let fingerprint = conn.peer_identity().and_then(|id| {
        id.downcast_ref::<Vec<rustls_pki_types::CertificateDer<'static>>>()
            .and_then(|certs| certs.first())
            .map(|cert| crate::identity::fingerprint_from_cert_der(cert.as_ref()))
    });
    PeerInfo {
        address,
        fingerprint,
    }
}

pub async fn handle_h3_connection(
    conn: quinn::Connection,
    store: Arc<SessionStore>,
    default_dest_dir: PathBuf,
    history: Arc<DownloadHistoryStore>,
    settings: Arc<SettingsStore>,
    app_handle: Option<AppHandle>,
) {
    let peer = extract_peer_info(&conn);
    let ctx = TransferContext {
        store,
        default_dest_dir,
        history,
        settings,
        app_handle,
    };
    let mut h3_conn: h3::server::Connection<h3_quinn::Connection, Bytes> =
        match h3::server::Connection::new(h3_quinn::Connection::new(conn)).await {
            Ok(c) => c,
            Err(err) => {
                log::warn!("HTTP/3 handshake failed from {}: {err}", peer.address);
                return;
            }
        };

    loop {
        match h3_conn.accept().await {
            Ok(Some(resolver)) => {
                let ctx = ctx.clone();
                let peer = peer.clone();
                tokio::spawn(async move {
                    let (req, stream) = match resolver.resolve_request().await {
                        Ok(pair) => pair,
                        Err(err) => {
                            log::warn!(
                                "Failed to resolve HTTP/3 request from {}: {err}",
                                peer.address
                            );
                            return;
                        }
                    };
                    handle_request(req, stream, &ctx, &peer).await;
                });
            }
            Ok(None) => break,
            Err(err) => {
                log::warn!("HTTP/3 accept error from {}: {err}", peer.address);
                break;
            }
        }
    }
}

async fn send_text_response(stream: &mut H3Stream, status: StatusCode, body: &str) {
    let Ok(response) = Response::builder().status(status).body(()) else {
        return;
    };
    if stream.send_response(response).await.is_err() {
        return;
    }
    if !body.is_empty()
        && stream
            .send_data(Bytes::copy_from_slice(body.as_bytes()))
            .await
            .is_err()
    {
        return;
    }
    let _ = stream.finish().await;
}

async fn send_json_response(stream: &mut H3Stream, status: StatusCode, json: String) {
    let Ok(response) = Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(())
    else {
        return;
    };
    if stream.send_response(response).await.is_err() {
        return;
    }
    if stream.send_data(Bytes::from(json)).await.is_err() {
        return;
    }
    let _ = stream.finish().await;
}

async fn handle_request(
    req: Request<()>,
    mut stream: H3Stream,
    ctx: &TransferContext,
    peer: &PeerInfo,
) {
    if req.method() != Method::POST {
        log::debug!(
            "Rejected HTTP/3 {} {} from {}",
            req.method(),
            req.uri().path(),
            peer.address
        );
        send_text_response(
            &mut stream,
            StatusCode::METHOD_NOT_ALLOWED,
            "Method Not Allowed",
        )
        .await;
        return;
    }

    let path = req.uri().path();
    let query_str = req.uri().query().unwrap_or("");

    match path {
        "/api/transfer/prepare-upload" => {
            handle_prepare_upload(&mut stream, ctx, peer).await;
        }
        "/api/transfer/upload" => {
            let params = parse_query(query_str);
            handle_upload(&mut stream, ctx, &params, peer).await;
        }
        "/api/transfer/cancel" => {
            let params = parse_query(query_str);
            handle_cancel(&mut stream, &ctx.store, &params, peer).await;
        }
        _ => {
            log::debug!("Unknown HTTP/3 path '{}' from {}", path, peer.address);
            send_text_response(&mut stream, StatusCode::NOT_FOUND, "Not Found").await;
        }
    }
}

async fn handle_prepare_upload(stream: &mut H3Stream, ctx: &TransferContext, peer: &PeerInfo) {
    let dest_dir = ctx.settings.resolve_download_dir(&ctx.default_dest_dir);
    if let Err(err) = tokio::fs::create_dir_all(&dest_dir).await {
        log::warn!(
            "Failed to ensure download directory '{}': {err}",
            dest_dir.display()
        );
    }

    let mut body = Vec::new();
    loop {
        match stream.recv_data().await {
            Ok(Some(mut chunk)) => {
                while chunk.has_remaining() {
                    let bytes = chunk.chunk();
                    if body.len() + bytes.len() > MAX_PREPARE_BODY_BYTES {
                        log::warn!(
                            "Rejected oversized prepare-upload body from {}",
                            peer.address
                        );
                        send_text_response(stream, StatusCode::BAD_REQUEST, "Invalid request body")
                            .await;
                        return;
                    }
                    body.extend_from_slice(bytes);
                    let len = bytes.len();
                    chunk.advance(len);
                }
            }
            Ok(None) => break,
            Err(err) => {
                log::warn!(
                    "Failed reading prepare-upload body from {}: {err}",
                    peer.address
                );
                send_text_response(stream, StatusCode::BAD_REQUEST, "Invalid request body").await;
                return;
            }
        }
    }

    let parsed: PrepareUploadRequest = match serde_json::from_slice(&body) {
        Ok(req) => req,
        Err(err) => {
            log::warn!("Invalid prepare-upload JSON from {}: {err}", peer.address);
            send_text_response(stream, StatusCode::BAD_REQUEST, "Invalid JSON").await;
            return;
        }
    };

    if parsed.files.is_empty() {
        log::warn!(
            "Rejected empty prepare-upload request from {}",
            peer.address
        );
        send_text_response(stream, StatusCode::BAD_REQUEST, "No files specified").await;
        return;
    }

    let file_count = parsed.files.len();
    let response_payload = ctx.store.create_session(&dest_dir, parsed);
    let json = match serde_json::to_string(&response_payload) {
        Ok(j) => j,
        Err(err) => {
            log::error!("Failed to serialize prepare-upload response: {err}");
            send_text_response(
                stream,
                StatusCode::INTERNAL_SERVER_ERROR,
                "Serialization error",
            )
            .await;
            return;
        }
    };

    let peer_fp = peer
        .fingerprint
        .as_deref()
        .map(crate::logging::short_fp)
        .unwrap_or_else(|| "none".to_string());
    log::info!(
        "Prepared incoming transfer session {} from {} (fp={peer_fp}, files={file_count}, dest={})",
        response_payload.session_id,
        peer.address,
        dest_dir.display()
    );
    send_json_response(stream, StatusCode::OK, json).await;
}

async fn handle_upload(
    stream: &mut H3Stream,
    ctx: &TransferContext,
    params: &HashMap<String, String>,
    peer: &PeerInfo,
) {
    let (Some(session_id), Some(file_id), Some(token)) = (
        params.get("sessionId"),
        params.get("fileId"),
        params.get("token"),
    ) else {
        log::warn!("Upload request missing parameters from {}", peer.address);
        send_text_response(stream, StatusCode::BAD_REQUEST, "Missing parameters").await;
        return;
    };

    let ValidatedUpload {
        session,
        temp_path,
        final_path,
        safe_name,
        file_type,
        size: _expected_size,
    } = match ctx.store.validate_and_get_file(session_id, file_id, token) {
        Ok(v) => v,
        Err(TransferError::SessionNotFound | TransferError::FileNotFound) => {
            log::warn!(
                "Upload rejected from {}: session '{session_id}' or file '{file_id}' not found",
                peer.address
            );
            send_text_response(stream, StatusCode::NOT_FOUND, "Not Found").await;
            return;
        }
        Err(TransferError::InvalidToken) => {
            log::warn!(
                "Upload rejected from {}: invalid token for session '{session_id}', file '{file_id}'",
                peer.address
            );
            send_text_response(stream, StatusCode::FORBIDDEN, "Forbidden").await;
            return;
        }
        Err(TransferError::SessionCanceled) => {
            log::debug!(
                "Upload rejected from {}: session '{session_id}' already canceled",
                peer.address
            );
            send_text_response(stream, StatusCode::CONFLICT, "Canceled").await;
            return;
        }
        Err(TransferError::AlreadyCompleted) => {
            log::warn!(
                "Upload rejected from {}: file '{file_id}' in session '{session_id}' already completed",
                peer.address
            );
            send_text_response(stream, StatusCode::CONFLICT, "Already uploaded").await;
            return;
        }
    };

    let file = match tokio::fs::File::create(&temp_path).await {
        Ok(f) => f,
        Err(err) => {
            log::error!(
                "Failed to create temp upload file '{}': {err}",
                temp_path.display()
            );
            send_text_response(
                stream,
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to create file",
            )
            .await;
            return;
        }
    };

    let mut writer = BufWriter::with_capacity(STREAM_CHUNK_SIZE, file);
    let mut bytes_received: u64 = 0;

    loop {
        if session.is_canceled() {
            drop(writer);
            let _ = tokio::fs::remove_file(&temp_path).await;
            log::info!("Aborted incoming upload '{safe_name}' (session {session_id} canceled)");
            send_text_response(stream, StatusCode::CONFLICT, "Canceled").await;
            return;
        }

        match stream.recv_data().await {
            Ok(Some(mut chunk)) => {
                while chunk.has_remaining() {
                    let bytes = chunk.chunk();
                    if let Err(err) = writer.write_all(bytes).await {
                        drop(writer);
                        let _ = tokio::fs::remove_file(&temp_path).await;
                        log::error!("Failed writing upload chunk for '{safe_name}': {err}");
                        send_text_response(
                            stream,
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "Write failed",
                        )
                        .await;
                        return;
                    }
                    let len = bytes.len();
                    bytes_received = bytes_received.saturating_add(len as u64);
                    chunk.advance(len);
                }
            }
            Ok(None) => break,
            Err(err) => {
                drop(writer);
                let _ = tokio::fs::remove_file(&temp_path).await;
                log::warn!(
                    "Upload stream read failed for '{safe_name}' from {}: {err}",
                    peer.address
                );
                send_text_response(stream, StatusCode::BAD_REQUEST, "Read failed").await;
                return;
            }
        }
    }

    if let Err(err) = writer.flush().await {
        drop(writer);
        let _ = tokio::fs::remove_file(&temp_path).await;
        log::error!("Failed flushing upload file '{safe_name}': {err}");
        send_text_response(stream, StatusCode::INTERNAL_SERVER_ERROR, "Flush failed").await;
        return;
    }
    drop(writer);

    if session.is_canceled() {
        let _ = tokio::fs::remove_file(&temp_path).await;
        log::info!(
            "Aborted incoming upload '{safe_name}' after flush (session {session_id} canceled)"
        );
        send_text_response(stream, StatusCode::CONFLICT, "Canceled").await;
        return;
    }

    let temp_clone = temp_path.clone();
    let final_clone = final_path.clone();
    let safe_name_clone = safe_name.clone();
    let file_type_clone = file_type.clone();
    let finalize_result = tokio::task::spawn_blocking(move || {
        finalize_upload(
            &temp_clone,
            &final_clone,
            &safe_name_clone,
            file_type_clone.as_deref(),
        )
    })
    .await;

    let saved_path = match finalize_result {
        Ok(Ok(path)) => path,
        Ok(Err(err)) => {
            log::error!("Failed to finalize upload '{safe_name}': {err}");
            let _ = tokio::fs::remove_file(&temp_path).await;
            send_text_response(stream, StatusCode::INTERNAL_SERVER_ERROR, "Finalize failed").await;
            return;
        }
        Err(err) => {
            log::error!("Finalize task panicked for '{safe_name}': {err}");
            let _ = tokio::fs::remove_file(&temp_path).await;
            send_text_response(stream, StatusCode::INTERNAL_SERVER_ERROR, "Finalize failed").await;
            return;
        }
    };

    ctx.store.mark_completed(session_id, file_id);

    let peer_fp = peer
        .fingerprint
        .as_deref()
        .map(crate::logging::short_fp)
        .unwrap_or_else(|| "none".to_string());
    log::info!(
        "Received file '{safe_name}' ({bytes_received} bytes) from {} (fp={peer_fp}, session={session_id})",
        peer.address
    );

    if ctx.settings.get().record_download_history {
        let entry = DownloadHistoryEntry::new(
            safe_name,
            bytes_received,
            file_type,
            saved_path.map(|p| p.to_string_lossy().into_owned()),
            peer.address.clone(),
            peer.fingerprint.clone(),
        );
        match ctx.history.record(entry) {
            Ok(entries) => {
                if let Some(app) = ctx.app_handle.as_ref() {
                    let _ = app.emit("download-history-updated", &entries);
                }
            }
            Err(err) => {
                log::warn!("Failed to record download history: {err}");
            }
        }
    }

    send_text_response(stream, StatusCode::OK, "").await;
}

fn finalize_upload(
    temp_path: &Path,
    final_path: &Path,
    safe_name: &str,
    file_type: Option<&str>,
) -> io::Result<Option<PathBuf>> {
    #[cfg(target_os = "android")]
    {
        match crate::host::transfer::android_store::publish_to_public_downloads(
            temp_path, safe_name, file_type,
        ) {
            Ok(()) => {
                let _ = fs::remove_file(temp_path);
                return Ok(None);
            }
            Err(err) => {
                log::warn!(
                    "Failed to publish '{safe_name}' to Android public Downloads ({err}); falling back to app downloads"
                );
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    let _ = (safe_name, file_type);

    fs::rename(temp_path, final_path)?;
    Ok(Some(final_path.to_path_buf()))
}

async fn handle_cancel(
    stream: &mut H3Stream,
    store: &SessionStore,
    params: &HashMap<String, String>,
    peer: &PeerInfo,
) {
    let Some(session_id) = params.get("sessionId") else {
        log::warn!("Cancel request missing sessionId from {}", peer.address);
        send_text_response(stream, StatusCode::BAD_REQUEST, "Missing sessionId").await;
        return;
    };

    if store.cancel_session(session_id) {
        log::info!(
            "Canceled transfer session {session_id} (requested by {})",
            peer.address
        );
        send_text_response(stream, StatusCode::OK, "").await;
    } else {
        log::debug!(
            "Cancel requested for unknown session {session_id} by {}",
            peer.address
        );
        send_text_response(stream, StatusCode::NOT_FOUND, "Session not found").await;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::generate_identity;
    use crate::tls::{build_server_config, connect_quic, ALPN_H3};
    use serde::{Deserialize, Serialize};
    use std::net::{IpAddr, UdpSocket};
    use uuid::Uuid;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct TestPrepareRequest {
        files: HashMap<String, TestPrepareEntry>,
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct TestPrepareEntry {
        id: String,
        file_name: String,
        size: u64,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TestPrepareResponse {
        session_id: String,
        files: HashMap<String, String>,
    }

    #[tokio::test]
    async fn h3_prepare_and_upload_roundtrip_over_mtls_quic() {
        use crate::settings::AppSettings;

        let server_id = generate_identity().unwrap();
        let client_id = generate_identity().unwrap();
        let dest_dir = std::env::temp_dir().join(format!("twinlink_h3_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dest_dir).unwrap();

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server_config = build_server_config(&server_id).unwrap();
        let server_ep = quinn::Endpoint::new(
            quinn::EndpointConfig::default(),
            Some(server_config),
            socket,
            Arc::new(quinn::TokioRuntime),
        )
        .unwrap();

        let store = Arc::new(SessionStore::new());
        let history = Arc::new(DownloadHistoryStore::in_memory());
        let settings = Arc::new(SettingsStore::in_memory_with(AppSettings::default()));
        let accept_ep = server_ep.clone();
        let accept_dest = dest_dir.clone();
        let accept_history = Arc::clone(&history);
        let accept_settings = Arc::clone(&settings);
        tokio::spawn(async move {
            if let Some(incoming) = accept_ep.accept().await {
                if let Ok(conn) = incoming.await {
                    handle_h3_connection(
                        conn,
                        store,
                        accept_dest,
                        accept_history,
                        accept_settings,
                        None,
                    )
                    .await;
                }
            }
        });

        let (client_ep, client_conn) = connect_quic(
            IpAddr::from([127, 0, 0, 1]),
            port,
            &client_id,
            Some(&server_id.fingerprint),
            ALPN_H3,
        )
        .await
        .unwrap();

        let (mut driver, mut send_request) =
            h3::client::new(h3_quinn::Connection::new(client_conn.clone()))
                .await
                .unwrap();
        tokio::spawn(async move {
            let _ = std::future::poll_fn(|cx| driver.poll_close(cx)).await;
        });

        let payload_bytes = b"hello http3 quic mtls transfer!";
        let mut files = HashMap::new();
        files.insert(
            "f0".to_string(),
            TestPrepareEntry {
                id: "f0".to_string(),
                file_name: "greeting.txt".to_string(),
                size: payload_bytes.len() as u64,
            },
        );
        let prepare_body = serde_json::to_vec(&TestPrepareRequest { files }).unwrap();

        let prepare_req = Request::builder()
            .method(Method::POST)
            .uri("https://twinlink/api/transfer/prepare-upload")
            .header("content-type", "application/json")
            .body(())
            .unwrap();
        let mut stream = send_request.send_request(prepare_req).await.unwrap();
        stream.send_data(Bytes::from(prepare_body)).await.unwrap();
        stream.finish().await.unwrap();

        let resp = stream.recv_response().await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let mut resp_bytes = Vec::new();
        while let Some(mut chunk) = stream.recv_data().await.unwrap() {
            while chunk.has_remaining() {
                let b = chunk.chunk();
                resp_bytes.extend_from_slice(b);
                let l = b.len();
                chunk.advance(l);
            }
        }
        let prepared: TestPrepareResponse = serde_json::from_slice(&resp_bytes).unwrap();
        let token = prepared.files.get("f0").unwrap();

        let upload_uri = format!(
            "https://twinlink/api/transfer/upload?sessionId={}&fileId=f0&token={}",
            prepared.session_id, token
        );
        let upload_req = Request::builder()
            .method(Method::POST)
            .uri(upload_uri)
            .header("content-type", "application/octet-stream")
            .header("content-length", payload_bytes.len())
            .body(())
            .unwrap();
        let mut upload_stream = send_request.send_request(upload_req).await.unwrap();
        upload_stream
            .send_data(Bytes::from_static(payload_bytes))
            .await
            .unwrap();
        upload_stream.finish().await.unwrap();

        let upload_resp = upload_stream.recv_response().await.unwrap();
        assert_eq!(upload_resp.status(), StatusCode::OK);

        let saved = fs::read(dest_dir.join("greeting.txt")).unwrap();
        assert_eq!(saved, payload_bytes);

        let recorded = history.list();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].file_name, "greeting.txt");
        assert_eq!(recorded[0].size, payload_bytes.len() as u64);
        assert_eq!(
            recorded[0].sender_fingerprint.as_deref(),
            Some(client_id.fingerprint.as_str())
        );

        client_conn.close(0u32.into(), b"done");
        client_ep.wait_idle().await;
        server_ep.close(0u32.into(), b"done");
        let _ = fs::remove_dir_all(&dest_dir);
    }

    #[tokio::test]
    async fn h3_respects_custom_download_dir_and_history_toggle() {
        use crate::settings::AppSettings;

        let server_id = generate_identity().unwrap();
        let client_id = generate_identity().unwrap();
        let default_dir =
            std::env::temp_dir().join(format!("twinlink_h3_default_{}", Uuid::new_v4()));
        let custom_dir =
            std::env::temp_dir().join(format!("twinlink_h3_custom_{}", Uuid::new_v4()));
        fs::create_dir_all(&default_dir).unwrap();

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server_config = build_server_config(&server_id).unwrap();
        let server_ep = quinn::Endpoint::new(
            quinn::EndpointConfig::default(),
            Some(server_config),
            socket,
            Arc::new(quinn::TokioRuntime),
        )
        .unwrap();

        let store = Arc::new(SessionStore::new());
        let history = Arc::new(DownloadHistoryStore::in_memory());
        let settings = Arc::new(SettingsStore::in_memory_with(AppSettings {
            download_dir: Some(custom_dir.to_string_lossy().into_owned()),
            record_download_history: false,
            ..AppSettings::default()
        }));

        let accept_ep = server_ep.clone();
        let accept_default = default_dir.clone();
        let accept_history = Arc::clone(&history);
        let accept_settings = Arc::clone(&settings);
        tokio::spawn(async move {
            if let Some(incoming) = accept_ep.accept().await {
                if let Ok(conn) = incoming.await {
                    handle_h3_connection(
                        conn,
                        store,
                        accept_default,
                        accept_history,
                        accept_settings,
                        None,
                    )
                    .await;
                }
            }
        });

        let (client_ep, client_conn) = connect_quic(
            IpAddr::from([127, 0, 0, 1]),
            port,
            &client_id,
            Some(&server_id.fingerprint),
            ALPN_H3,
        )
        .await
        .unwrap();

        let (mut driver, mut send_request) =
            h3::client::new(h3_quinn::Connection::new(client_conn.clone()))
                .await
                .unwrap();
        tokio::spawn(async move {
            let _ = std::future::poll_fn(|cx| driver.poll_close(cx)).await;
        });

        let payload_bytes = b"custom folder payload";
        let mut files = HashMap::new();
        files.insert(
            "f0".to_string(),
            TestPrepareEntry {
                id: "f0".to_string(),
                file_name: "note.txt".to_string(),
                size: payload_bytes.len() as u64,
            },
        );
        let prepare_body = serde_json::to_vec(&TestPrepareRequest { files }).unwrap();

        let prepare_req = Request::builder()
            .method(Method::POST)
            .uri("https://twinlink/api/transfer/prepare-upload")
            .header("content-type", "application/json")
            .body(())
            .unwrap();
        let mut stream = send_request.send_request(prepare_req).await.unwrap();
        stream.send_data(Bytes::from(prepare_body)).await.unwrap();
        stream.finish().await.unwrap();

        let resp = stream.recv_response().await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let mut resp_bytes = Vec::new();
        while let Some(mut chunk) = stream.recv_data().await.unwrap() {
            while chunk.has_remaining() {
                let b = chunk.chunk();
                resp_bytes.extend_from_slice(b);
                let l = b.len();
                chunk.advance(l);
            }
        }
        let prepared: TestPrepareResponse = serde_json::from_slice(&resp_bytes).unwrap();
        let token = prepared.files.get("f0").unwrap();

        let upload_uri = format!(
            "https://twinlink/api/transfer/upload?sessionId={}&fileId=f0&token={}",
            prepared.session_id, token
        );
        let upload_req = Request::builder()
            .method(Method::POST)
            .uri(upload_uri)
            .header("content-type", "application/octet-stream")
            .header("content-length", payload_bytes.len())
            .body(())
            .unwrap();
        let mut upload_stream = send_request.send_request(upload_req).await.unwrap();
        upload_stream
            .send_data(Bytes::from_static(payload_bytes))
            .await
            .unwrap();
        upload_stream.finish().await.unwrap();

        let upload_resp = upload_stream.recv_response().await.unwrap();
        assert_eq!(upload_resp.status(), StatusCode::OK);

        assert!(!default_dir.join("note.txt").exists());
        assert_eq!(
            fs::read(custom_dir.join("note.txt")).unwrap(),
            payload_bytes
        );
        assert!(history.list().is_empty());

        client_conn.close(0u32.into(), b"done");
        client_ep.wait_idle().await;
        server_ep.close(0u32.into(), b"done");
        let _ = fs::remove_dir_all(&default_dir);
        let _ = fs::remove_dir_all(&custom_dir);
    }
}
