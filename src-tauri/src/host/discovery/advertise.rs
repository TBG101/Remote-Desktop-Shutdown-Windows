use std::sync::OnceLock;

use mdns_sd::{ServiceDaemon, ServiceInfo};

pub const SERVICE_TYPE: &str = "_rdesk._udp.local.";
pub const COMMAND_PORT: u16 = 8888;

static DAEMON: OnceLock<ServiceDaemon> = OnceLock::new();

pub fn advertise(hostname: &str, transfer_port: Option<u16>) -> Result<(), Box<dyn std::error::Error>> {
    let mdns = ServiceDaemon::new()?;

    let port_str = transfer_port.map(|p| p.to_string());
    let properties: Vec<(&str, &str)> = port_str
        .as_deref()
        .map(|p| vec![("transfer_port", p)])
        .unwrap_or_default();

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
