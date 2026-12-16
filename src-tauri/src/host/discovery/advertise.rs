use std::sync::{Mutex, OnceLock};

use mdns_sd::{ServiceDaemon, ServiceInfo};

pub const SERVICE_TYPE: &str = "_twinlink._udp.local.";
pub const COMMAND_PORT: u16 = 8888;

struct ActiveAdvertisement {
    daemon: ServiceDaemon,
    fullname: String,
}

static ADVERTISER: OnceLock<Mutex<Option<ActiveAdvertisement>>> = OnceLock::new();

fn advertiser_lock() -> &'static Mutex<Option<ActiveAdvertisement>> {
    ADVERTISER.get_or_init(|| Mutex::new(None))
}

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
        "twinlink-host".to_string()
    } else {
        label
    }
}

pub fn start_or_update(
    hostname: &str,
    quic_port: u16,
    fingerprint: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut guard = advertiser_lock().lock().unwrap_or_else(|e| e.into_inner());

    if let Some(prev) = guard.take() {
        let _ = prev.daemon.unregister(&prev.fullname);
        let _ = prev.daemon.shutdown();
    }

    let mdns = ServiceDaemon::new()?;

    let port_str = quic_port.to_string();
    let mut properties: Vec<(&str, &str)> = vec![
        ("device_type", current_device_type()),
        ("os", current_os()),
        ("transfer_port", port_str.as_str()),
        ("protocol", "quic"),
    ];
    if !fingerprint.is_empty() {
        properties.push(("fingerprint", fingerprint));
    }

    let host_label = sanitize_mdns_host_label(hostname);
    let info = ServiceInfo::new(
        SERVICE_TYPE,
        hostname,
        &format!("{host_label}.local."),
        "",
        quic_port,
        properties.as_slice(),
    )?
    .enable_addr_auto();

    let fullname = info.get_fullname().to_string();
    mdns.register(info)?;

    log::info!(
        "mDNS advertisement active: name='{}', port={quic_port}, type={}, os={}, fp={}",
        hostname,
        current_device_type(),
        current_os(),
        if fingerprint.is_empty() {
            "none".to_string()
        } else {
            crate::logging::short_fp(fingerprint)
        }
    );

    *guard = Some(ActiveAdvertisement {
        daemon: mdns,
        fullname,
    });
    Ok(())
}

#[allow(dead_code)]
pub fn advertise(
    hostname: &str,
    quic_port: u16,
    fingerprint: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    start_or_update(hostname, quic_port, fingerprint)
}

pub fn stop() {
    let mut guard = advertiser_lock().lock().unwrap_or_else(|e| e.into_inner());

    if let Some(prev) = guard.take() {
        log::info!("Stopping mDNS advertisement ({})", prev.fullname);
        let _ = prev.daemon.unregister(&prev.fullname);
        let _ = prev.daemon.shutdown();
    }
}

#[cfg_attr(not(desktop), allow(dead_code))]
pub fn shutdown() {
    stop();
}

#[cfg(test)]
mod tests {
    use super::sanitize_mdns_host_label;

    #[test]
    fn sanitizes_spaces_and_punctuation_for_mdns_host() {
        assert_eq!(sanitize_mdns_host_label("Pixel 8 Pro"), "pixel-8-pro");
        assert_eq!(sanitize_mdns_host_label("  My_PC!! "), "my-pc");
        assert_eq!(sanitize_mdns_host_label("---"), "twinlink-host");
        assert_eq!(sanitize_mdns_host_label(""), "twinlink-host");

        let long_name = "a".repeat(80);
        assert_eq!(sanitize_mdns_host_label(&long_name).len(), 63);
    }
}
