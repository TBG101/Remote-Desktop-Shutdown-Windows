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

pub fn advertise(hostname: &str, transfer_port: Option<u16>) -> Result<(), Box<dyn std::error::Error>> {
    let mdns = ServiceDaemon::new()?;

    let port_str = transfer_port.map(|p| p.to_string());
    let mut properties: Vec<(&str, &str)> = vec![
        ("device_type", current_device_type()),
        ("os", current_os()),
    ];
    if let Some(p) = port_str.as_deref() {
        properties.push(("transfer_port", p));
    }

    let info = ServiceInfo::new(
        SERVICE_TYPE,
        hostname,
        &format!("{hostname}.local."),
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

pub fn shutdown() {
    if let Some(daemon) = DAEMON.get() {
        let _ = daemon.shutdown();
    }
}
