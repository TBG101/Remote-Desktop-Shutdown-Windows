#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use std::process::Command;

#[cfg(target_os = "windows")]
pub fn reboot() {
    if let Err(err) = Command::new("cmd").args(["/C", "shutdown /r"]).output() {
        eprintln!("Failed to execute Windows reboot command: {err}");
    }
}

#[cfg(target_os = "linux")]
pub fn reboot() {
    match Command::new("systemctl").arg("reboot").output() {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            eprintln!("systemctl reboot failed ({}): {stderr}", out.status);
            if let Err(err) = Command::new("shutdown").args(["-r", "now"]).output() {
                eprintln!("Failed to execute fallback Linux reboot command: {err}");
            }
        }
        Err(err) => {
            eprintln!("Failed to execute systemctl reboot: {err}");
            if let Err(fallback_err) = Command::new("shutdown").args(["-r", "now"]).output() {
                eprintln!("Failed to execute fallback Linux reboot command: {fallback_err}");
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub fn reboot() {
    if let Err(err) = Command::new("osascript")
        .args(["-e", "tell app \"System Events\" to restart"])
        .output()
    {
        eprintln!("Failed to execute macOS reboot command: {err}");
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
#[allow(dead_code)]
pub fn reboot() {}
