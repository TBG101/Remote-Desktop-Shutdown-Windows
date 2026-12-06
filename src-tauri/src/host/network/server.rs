use std::sync::Arc;

use crate::host::network::protocol;
use crate::settings::SettingsStore;

const MAX_CONTROL_STREAM_BYTES: usize = 64 * 1024;

pub async fn handle_control_connection(conn: quinn::Connection, settings: Arc<SettingsStore>) {
    let datagram_conn = conn.clone();
    let datagram_settings = Arc::clone(&settings);
    let datagram_task = tokio::spawn(async move {
        while let Ok(datagram) = datagram_conn.read_datagram().await {
            let _ = protocol::handle_command(&datagram, &datagram_settings);
        }
    });

    while let Ok(mut recv) = conn.accept_uni().await {
        let stream_settings = Arc::clone(&settings);
        tokio::spawn(async move {
            if let Ok(bytes) = recv.read_to_end(MAX_CONTROL_STREAM_BYTES).await {
                let _ = protocol::handle_command(&bytes, &stream_settings);
            }
        });
    }

    datagram_task.abort();
}
