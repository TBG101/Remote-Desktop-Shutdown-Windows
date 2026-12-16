use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;

use mdns_sd::{ServiceDaemon, ServiceEvent};
use tauri::{AppHandle, Emitter, State};

use crate::client::models::{DeviceOs, DeviceType, TwinLinkHost};
use crate::identity::IdentityState;

const SERVICE_TYPE: &str = "_twinlink._udp.local.";

pub struct DiscoveryState {
    inner: Arc<Mutex<DiscoveryInner>>,
}

struct DiscoveryInner {
    daemon: Option<ServiceDaemon>,
    hosts: HashMap<String, TwinLinkHost>,
    generation: u64,
}

impl DiscoveryState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(DiscoveryInner {
                daemon: None,
                hosts: HashMap::new(),
                generation: 0,
            })),
        }
    }

    fn stop_locked(inner: &mut DiscoveryInner) {
        inner.generation = inner.generation.wrapping_add(1);
        inner.hosts.clear();
        if let Some(daemon) = inner.daemon.take() {
            let _ = daemon.stop_browse(SERVICE_TYPE);
            let _ = daemon.shutdown();
        }
    }
}

fn sorted_hosts(map: &HashMap<String, TwinLinkHost>) -> Vec<TwinLinkHost> {
    let mut list: Vec<TwinLinkHost> = map.values().cloned().collect();
    list.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.address.cmp(&b.address)));
    list
}

fn parse_device_info(
    device_type_raw: Option<&str>,
    os_raw: Option<&str>,
) -> (DeviceType, DeviceOs) {
    let os = match os_raw
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("windows") => DeviceOs::Windows,
        Some("linux") => DeviceOs::Linux,
        Some("macos") => DeviceOs::Macos,
        Some("android") => DeviceOs::Android,
        Some("ios") => DeviceOs::Ios,
        _ => DeviceOs::Unknown,
    };

    let device_type = match device_type_raw
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("android") => DeviceType::Android,
        Some("ios") => DeviceType::Ios,
        Some("desktop") => DeviceType::Desktop,
        _ if os == DeviceOs::Android => DeviceType::Android,
        _ if os == DeviceOs::Ios => DeviceType::Ios,
        _ => DeviceType::Desktop,
    };

    let os = if os == DeviceOs::Unknown {
        match device_type {
            DeviceType::Android => DeviceOs::Android,
            DeviceType::Ios => DeviceOs::Ios,
            DeviceType::Desktop => DeviceOs::Unknown,
        }
    } else {
        os
    };

    (device_type, os)
}

fn parse_fingerprint(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_uppercase)
}

fn is_self_device(peer_fingerprint: Option<&str>, own_fingerprint: &str) -> bool {
    peer_fingerprint == Some(own_fingerprint)
}

fn clean_instance_name(fullname: &str) -> String {
    fullname
        .strip_suffix("._twinlink._udp.local.")
        .or_else(|| fullname.strip_suffix('.'))
        .unwrap_or(fullname)
        .to_string()
}

#[tauri::command]
pub fn start_discovery(
    app: AppHandle,
    state: State<'_, DiscoveryState>,
    identity: State<'_, IdentityState>,
) -> Result<(), String> {
    let daemon = ServiceDaemon::new().map_err(|e| {
        log::warn!("Failed to start mDNS discovery daemon: {e}");
        format!("Failed to start mDNS daemon: {e}")
    })?;
    let receiver = daemon.browse(SERVICE_TYPE).map_err(|e| {
        log::warn!("Failed to browse mDNS service {SERVICE_TYPE}: {e}");
        format!("Failed to browse mDNS service: {e}")
    })?;

    let own_fingerprint = identity.fingerprint().to_string();
    let generation = {
        let mut guard = state.inner.lock().map_err(|_| "Discovery lock poisoned")?;
        DiscoveryState::stop_locked(&mut guard);
        guard.daemon = Some(daemon);
        guard.generation
    };

    log::info!("Started LAN mDNS discovery (gen={generation})");

    let _ = app.emit("hosts-updated", Vec::<TwinLinkHost>::new());

    let inner = Arc::clone(&state.inner);
    thread::spawn(move || {
        while let Ok(event) = receiver.recv() {
            let mut guard = match inner.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            if guard.generation != generation {
                break;
            }

            let changed = match event {
                ServiceEvent::ServiceResolved(info) => {
                    let address = info
                        .get_addresses_v4()
                        .into_iter()
                        .next()
                        .map(|ip| ip.to_string());

                    if let Some(address) = address {
                        let fullname = info.get_fullname().to_string();
                        let name = clean_instance_name(&fullname);
                        let transfer_port = info
                            .get_property_val_str("transfer_port")
                            .and_then(|s| s.parse::<u16>().ok());
                        let (device_type, os) = parse_device_info(
                            info.get_property_val_str("device_type"),
                            info.get_property_val_str("os"),
                        );
                        let fingerprint =
                            parse_fingerprint(info.get_property_val_str("fingerprint"));

                        if is_self_device(fingerprint.as_deref(), &own_fingerprint) {
                            log::debug!("Filtered self mDNS advertisement '{name}' ({address})");
                            guard.hosts.remove(&fullname).is_some()
                        } else {
                            let port = info.get_port();
                            let fp_short = fingerprint
                                .as_deref()
                                .map(crate::logging::short_fp)
                                .unwrap_or_else(|| "none".to_string());
                            log::debug!(
                                "Discovered host '{name}' at {address}:{port} (type={device_type:?}, os={os:?}, fp={fp_short})"
                            );
                            guard.hosts.insert(
                                fullname,
                                TwinLinkHost {
                                    name,
                                    address,
                                    port,
                                    transfer_port,
                                    device_type,
                                    os,
                                    fingerprint,
                                },
                            );
                            true
                        }
                    } else {
                        false
                    }
                }
                ServiceEvent::ServiceRemoved(_, fullname) => {
                    let removed = guard.hosts.remove(&fullname).is_some();
                    if removed {
                        log::debug!(
                            "Host removed from LAN discovery: {}",
                            clean_instance_name(&fullname)
                        );
                    }
                    removed
                }
                _ => false,
            };

            if changed {
                let snapshot = sorted_hosts(&guard.hosts);
                drop(guard);
                let _ = app.emit("hosts-updated", snapshot);
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub fn stop_discovery(state: State<'_, DiscoveryState>) -> Result<(), String> {
    let mut guard = state.inner.lock().map_err(|_| "Discovery lock poisoned")?;
    log::info!("Stopping LAN mDNS discovery (gen={})", guard.generation);
    DiscoveryState::stop_locked(&mut guard);
    Ok(())
}

#[tauri::command]
pub fn get_hosts(state: State<'_, DiscoveryState>) -> Result<Vec<TwinLinkHost>, String> {
    let guard = state.inner.lock().map_err(|_| "Discovery lock poisoned")?;
    Ok(sorted_hosts(&guard.hosts))
}

#[cfg(test)]
mod tests {
    use super::{is_self_device, parse_fingerprint};

    #[test]
    fn parses_and_normalizes_fingerprint() {
        assert_eq!(parse_fingerprint(None), None);
        assert_eq!(parse_fingerprint(Some("")), None);
        assert_eq!(parse_fingerprint(Some("   \t ")), None);
        assert_eq!(
            parse_fingerprint(Some("  abcd1234ef  ")),
            Some("ABCD1234EF".to_string())
        );
        assert_eq!(
            parse_fingerprint(Some("4BADDE53A7F7")),
            Some("4BADDE53A7F7".to_string())
        );
    }

    #[test]
    fn filters_own_device_by_fingerprint() {
        let own = "4BADDE53A7F7CDEEED93189FD898E02BF6B4806CA4C05DE0ACE08319B86552FA";
        assert!(is_self_device(Some(own), own));
        assert!(!is_self_device(Some("0000"), own));
        assert!(!is_self_device(None, own));
    }
}
