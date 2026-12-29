use std::process::Command;

#[derive(Default, Clone)]
pub struct SystemInfo {
    pub computer: String,
    pub windows: String,
    pub cpu: String,
    pub architecture: String,
}

fn command_output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn registry_value(key: &str, name: &str) -> String {
    let output = command_output(
        "reg",
        &["query", key, "/v", name]
    );

    for line in output.lines() {
        let line = line.trim();

        if line.starts_with(name) {
            if let Some(index) = line.find("REG_SZ") {
                return line[index + 6..].trim().to_string();
            }

            if let Some(index) = line.find("REG_DWORD") {
                return line[index + 9..].trim().to_string();
            }
        }
    }

    String::new()
}

pub fn collect() -> SystemInfo {
    let key = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";

    let product = registry_value(key, "ProductName");
    let display = registry_value(key, "DisplayVersion");
    let build = registry_value(key, "CurrentBuildNumber");

    let windows = format!(
        "{} {} (Build {})",
        product,
        display,
        build
    );

    let cpu = std::env::var("PROCESSOR_IDENTIFIER")
        .unwrap_or_else(|_| "Unknown".to_string());

    let computer = std::env::var("COMPUTERNAME")
        .unwrap_or_else(|_| "Unknown".to_string());

    let architecture = std::env::var("PROCESSOR_ARCHITECTURE")
        .unwrap_or_else(|_| "Unknown".to_string());

    SystemInfo {
        computer,
        windows,
        cpu,
        architecture,
    }
}
