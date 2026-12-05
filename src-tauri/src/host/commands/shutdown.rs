#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use std::process::Command;

#[cfg(target_os = "windows")]
pub fn shutdown() {
    if let Err(err) = Command::new("cmd").args(["/C", "shutdown /s"]).output() {
        eprintln!("Failed to execute Windows shutdown command: {err}");
    }
}

#[cfg(target_os = "linux")]
pub fn shutdown() {
    match Command::new("systemctl").arg("poweroff").output() {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            eprintln!("systemctl poweroff failed ({}): {stderr}", out.status);
            if let Err(err) = Command::new("shutdown").args(["-h", "now"]).output() {
                eprintln!("Failed to execute fallback Linux shutdown command: {err}");
            }
        }
        Err(err) => {
            eprintln!("Failed to execute systemctl poweroff: {err}");
            if let Err(fallback_err) = Command::new("shutdown").args(["-h", "now"]).output() {
                eprintln!("Failed to execute fallback Linux shutdown command: {fallback_err}");
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub fn shutdown() {
    if let Err(err) = Command::new("osascript")
        .args(["-e", "tell app \"System Events\" to shut down"])
        .output()
    {
        eprintln!("Failed to execute macOS shutdown command: {err}");
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
#[allow(dead_code)]
pub fn shutdown() {}
