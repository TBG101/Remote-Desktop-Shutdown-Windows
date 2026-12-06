#[cfg(any(desktop, target_os = "android"))]
use std::process::Command;

#[cfg(any(desktop, target_os = "android"))]
fn non_empty_trimmed(raw: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(raw).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(target_os = "android")]
pub fn get_hostname() -> Result<String, std::io::Error> {
    for prop in [
        "ro.product.marketname",
        "ro.product.model",
        "ro.product.device",
    ] {
        if let Ok(output) = Command::new("getprop").arg(prop).output() {
            if let Some(name) = non_empty_trimmed(&output.stdout) {
                return Ok(name);
            }
        }
    }

    if let Ok(output) = Command::new("hostname").output() {
        if let Some(name) = non_empty_trimmed(&output.stdout) {
            if !name.eq_ignore_ascii_case("localhost") {
                return Ok(name);
            }
        }
    }

    Ok("Android Device".to_string())
}

#[cfg(all(desktop, not(target_os = "android")))]
pub fn get_hostname() -> Result<String, std::io::Error> {
    match Command::new("hostname").output() {
        Ok(output) => {
            Ok(non_empty_trimmed(&output.stdout).unwrap_or_else(|| "Desktop".to_string()))
        }
        Err(_) => Ok("Desktop".to_string()),
    }
}

#[cfg(all(not(desktop), not(target_os = "android")))]
pub fn get_hostname() -> Result<String, std::io::Error> {
    Ok("Mobile Device".to_string())
}
