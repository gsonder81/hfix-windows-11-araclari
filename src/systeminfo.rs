use std::os::windows::process::CommandExt;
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
        .creation_flags(0x0800_0000)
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
    let build_text = registry_value(key, "CurrentBuildNumber");

    let build = build_text.parse::<u32>().unwrap_or(0);

    let windows_name = if build >= 22000 {
        "Windows 11"
    } else if build >= 10240 {
        "Windows 10"
    } else if !product.is_empty() {
        product.as_str()
    } else {
        "Windows (sürüm belirlenemedi)"
    };

    let windows = if build > 0 {
        format!(
            "{} {} (Build {})",
            windows_name,
            display,
            build
        )
    } else {
        windows_name.to_string()
    };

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
