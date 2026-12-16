use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

const HISTORY_FILE_NAME: &str = "download_history.json";
const HISTORY_TEMP_FILE_NAME: &str = "download_history.json.tmp";
const MAX_HISTORY_ENTRIES: usize = 200;

/// A single completed file download received by the host transfer server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadHistoryEntry {
    pub id: String,
    pub file_name: String,
    pub size: u64,
    pub file_type: Option<String>,
    pub saved_path: Option<String>,
    pub sender_address: String,
    pub sender_fingerprint: Option<String>,
    pub timestamp_ms: u64,
}

impl DownloadHistoryEntry {
    pub fn new(
        file_name: String,
        size: u64,
        file_type: Option<String>,
        saved_path: Option<String>,
        sender_address: String,
        sender_fingerprint: Option<String>,
    ) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Self {
            id: Uuid::new_v4().to_string(),
            file_name,
            size,
            file_type,
            saved_path,
            sender_address,
            sender_fingerprint,
            timestamp_ms,
        }
    }
}

/// Thread-safe, disk-backed store for received download history.
pub struct DownloadHistoryStore {
    storage_dir: Option<PathBuf>,
    entries: Mutex<Vec<DownloadHistoryEntry>>,
}

impl DownloadHistoryStore {
    /// Loads persisted download history from `app_data_dir`, or starts empty if
    /// the file does not exist or cannot be parsed.
    pub fn load_or_create(app_data_dir: &Path) -> Self {
        let path = app_data_dir.join(HISTORY_FILE_NAME);
        let entries = match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<Vec<DownloadHistoryEntry>>(&raw) {
                Ok(mut parsed) => {
                    parsed.truncate(MAX_HISTORY_ENTRIES);
                    parsed
                }
                Err(err) => {
                    log::warn!(
                        "Failed to parse download history at {}: {err}; starting fresh",
                        path.display()
                    );
                    Vec::new()
                }
            },
            Err(_) => Vec::new(),
        };

        Self {
            storage_dir: Some(app_data_dir.to_path_buf()),
            entries: Mutex::new(entries),
        }
    }

    /// Creates an in-memory store with no disk persistence (useful for tests).
    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self {
            storage_dir: None,
            entries: Mutex::new(Vec::new()),
        }
    }

    /// Prepends a new download entry (newest first), caps the list, and persists to disk.
    pub fn record(&self, entry: DownloadHistoryEntry) -> Result<Vec<DownloadHistoryEntry>, String> {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(0, entry);
        guard.truncate(MAX_HISTORY_ENTRIES);
        let snapshot = guard.clone();
        drop(guard);

        self.persist(&snapshot)?;
        Ok(snapshot)
    }

    /// Returns a snapshot of all recorded download entries (newest first).
    pub fn list(&self) -> Vec<DownloadHistoryEntry> {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    }

    /// Removes a single entry by ID and persists the updated list.
    pub fn delete(&self, id: &str) -> Result<Vec<DownloadHistoryEntry>, String> {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|entry| entry.id != id);
        let snapshot = guard.clone();
        drop(guard);

        self.persist(&snapshot)?;
        Ok(snapshot)
    }

    /// Clears all download history entries and persists the empty list.
    pub fn clear(&self) -> Result<Vec<DownloadHistoryEntry>, String> {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
        drop(guard);

        let empty = Vec::new();
        self.persist(&empty)?;
        Ok(empty)
    }

    fn persist(&self, entries: &[DownloadHistoryEntry]) -> Result<(), String> {
        let Some(dir) = &self.storage_dir else {
            return Ok(());
        };

        fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create app data dir for history: {e}"))?;

        let temp_path = dir.join(HISTORY_TEMP_FILE_NAME);
        let final_path = dir.join(HISTORY_FILE_NAME);

        let json = serde_json::to_string_pretty(entries)
            .map_err(|e| format!("Failed to serialize download history: {e}"))?;

        fs::write(&temp_path, json.as_bytes())
            .map_err(|e| format!("Failed to write temp download history: {e}"))?;

        fs::rename(&temp_path, &final_path)
            .map_err(|e| format!("Failed to persist download history: {e}"))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry(name: &str, size: u64) -> DownloadHistoryEntry {
        DownloadHistoryEntry::new(
            name.to_string(),
            size,
            Some("text/plain".to_string()),
            Some(format!("/downloads/{name}")),
            "192.168.1.42".to_string(),
            Some("ABCDEF1234567890".to_string()),
        )
    }

    #[test]
    fn record_persist_delete_and_clear_round_trip() {
        let dir = std::env::temp_dir().join(format!("twinlink_history_test_{}", Uuid::new_v4()));
        let store = DownloadHistoryStore::load_or_create(&dir);
        assert!(store.list().is_empty());

        let first = sample_entry("first.txt", 100);
        let second = sample_entry("second.txt", 200);
        let first_id = first.id.clone();

        store.record(first).expect("record first");
        store.record(second).expect("record second");

        let reloaded = DownloadHistoryStore::load_or_create(&dir);
        let list = reloaded.list();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].file_name, "second.txt");
        assert_eq!(list[1].file_name, "first.txt");

        reloaded.delete(&first_id).expect("delete first");
        let after_delete = DownloadHistoryStore::load_or_create(&dir).list();
        assert_eq!(after_delete.len(), 1);
        assert_eq!(after_delete[0].file_name, "second.txt");

        reloaded.clear().expect("clear");
        let after_clear = DownloadHistoryStore::load_or_create(&dir).list();
        assert!(after_clear.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn record_caps_at_max_entries() {
        let store = DownloadHistoryStore::in_memory();
        for idx in 0..(MAX_HISTORY_ENTRIES + 15) {
            store
                .record(sample_entry(&format!("file-{idx}.bin"), idx as u64))
                .expect("record");
        }

        let list = store.list();
        assert_eq!(list.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(
            list[0].file_name,
            format!("file-{}.bin", MAX_HISTORY_ENTRIES + 14)
        );
    }
}
