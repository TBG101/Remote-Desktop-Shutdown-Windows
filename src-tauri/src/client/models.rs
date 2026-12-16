use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeviceType {
    Android,
    Ios,
    Desktop,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeviceOs {
    Windows,
    Linux,
    Macos,
    Android,
    Ios,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TwinLinkHost {
    pub name: String,
    pub address: String,
    pub port: u16,
    pub transfer_port: Option<u16>,
    pub device_type: DeviceType,
    pub os: DeviceOs,
    #[serde(default)]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TransferStatus {
    Preparing,
    Uploading,
    Completed,
    Canceled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub status: TransferStatus,
    pub total_files: usize,
    pub completed_files: usize,
    pub current_file_name: String,
    pub bytes_sent: u64,
    pub total_bytes: u64,
    pub error_message: Option<String>,
}
