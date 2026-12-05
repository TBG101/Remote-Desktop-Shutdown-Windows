use std::sync::OnceLock;

use mdns_sd::{ServiceDaemon, ServiceInfo};

pub const SERVICE_TYPE: &str = "_rdesk._udp.local.";
pub const COMMAND_PORT: u16 = 8888;

static DAEMON: OnceLock<ServiceDaemon> = OnceLock::new();

fn current_device_type() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else {
        "desktop"
    }
}

fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else {
        std::env::consts::OS
    }
}

pub(crate) fn sanitize_mdns_host_label(name: &str) -> String {
    let mut label = String::with_capacity(name.len().min(63));
    let mut last_was_hyphen = true;

    for ch in name.chars() {
        if label.len() >= 63 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            label.push(ch.to_ascii_lowercase());
            last_was_hyphen = false;
        } else if !last_was_hyphen {
            label.push('-');
            last_was_hyphen = true;
        }
    }

    while label.ends_with('-') {
        label.pop();
    }

    if label.is_empty() {
        "rdesk-host".to_string()
    } else {
        label
    }
}

pub fn advertise(
    hostname: &str,
    transfer_port: Option<u16>,
    fingerprint: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mdns = ServiceDaemon::new()?;

    let port_str = transfer_port.map(|p| p.to_string());
    let mut properties: Vec<(&str, &str)> = vec![
        ("device_type", current_device_type()),
        ("os", current_os()),
    ];
    if let Some(p) = port_str.as_deref() {
        properties.push(("transfer_port", p));
    }
    if !fingerprint.is_empty() {
        properties.push(("fingerprint", fingerprint));
    }

    let host_label = sanitize_mdns_host_label(hostname);
    let info = ServiceInfo::new(
        SERVICE_TYPE,
        hostname,
        &format!("{host_label}.local."),
        "",
        COMMAND_PORT,
        properties.as_slice(),
    )?
    .enable_addr_auto();

    mdns.register(info)?;

    // Keep alive
    let _ = DAEMON.set(mdns);
    Ok(())
}

#[cfg_attr(not(desktop), allow(dead_code))]
pub fn shutdown() {
    if let Some(daemon) = DAEMON.get() {
        let _ = daemon.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize_mdns_host_label;

    #[test]
    fn sanitizes_spaces_and_punctuation_for_mdns_host() {
        assert_eq!(sanitize_mdns_host_label("Pixel 8 Pro"), "pixel-8-pro");
        assert_eq!(sanitize_mdns_host_label("  My_PC!! "), "my-pc");
        assert_eq!(sanitize_mdns_host_label("---"), "rdesk-host");
        assert_eq!(sanitize_mdns_host_label(""), "rdesk-host");

        let long_name = "a".repeat(80);
        assert_eq!(sanitize_mdns_host_label(&long_name).len(), 63);
    }
}
