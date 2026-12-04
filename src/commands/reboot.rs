use std::process::Command;

pub fn reboot() {
    let output = Command::new("cmd")
        .args(["/C", "shutdown /r"])
        .output()
        .expect("failed to execute process");

    let _ = String::from_utf8_lossy(&output.stdout);
}
