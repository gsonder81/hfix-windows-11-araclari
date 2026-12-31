use std::os::windows::process::CommandExt;
use std::process::Command;

#[derive(Clone, Default)]
pub struct DiskInfo {
    pub name: String,
    pub media_type: String,
    pub size: String,
    pub health: String,
}



fn native_scan() -> Vec<DiskInfo> {
    let disks = sysinfo::Disks::new_with_refreshed_list();

    disks.iter().map(|disk| DiskInfo {
        name: {
            let label = disk.name().to_string_lossy().to_string();
            let mount = disk.mount_point().display().to_string();

            if label.trim().is_empty() {
                format!("Disk Birimi ({})", mount)
            } else {
                format!("{} ({})", label, mount)
            }
        },
        media_type: "Volume".to_string(),
        size: crate::fb(disk.total_space() as f64),
        health: "Unknown".to_string(),
    }).collect()
}

fn fallback_scan() -> Vec<DiskInfo> {
    let output = Command::new("powershell")
        .creation_flags(0x0800_0000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-WmiObject Win32_DiskDrive | Select-Object Model,Size,Status | ConvertTo-Json -Compress"
        ])
        .output();

    let Ok(output) = output else {
        return native_scan();
    };

    if !output.status.success() {
        let path = std::env::temp_dir().join("HFix_Hardware_Fallback.log");
        let message = format!(
            "Fallback exit code: {:?}\nSTDERR:\n{}\nSTDOUT:\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        let _ = std::fs::write(path, message);
        return native_scan();
    }

    let text = String::from_utf8_lossy(&output.stdout);

    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return native_scan();
    };

    let items = if let Some(a) = value.as_array() {
        a.clone()
    } else {
        vec![value]
    };

    items.iter().map(|item| DiskInfo {
        name: item["Model"].as_str().unwrap_or("Unknown").to_string(),
        media_type: "Unknown".to_string(),
        size: item["Size"]
            .as_u64()
            .or_else(|| item["Size"].as_str().and_then(|s| s.parse::<u64>().ok()))
            .map(|n| crate::fb(n as f64))
            .unwrap_or_else(|| "-".to_string()),
        health: "Unknown".to_string(),
    }).collect()
}

pub fn scan() -> Vec<DiskInfo> {
    let script = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$disks = @(Get-PhysicalDisk | Select-Object FriendlyName, MediaType, Size, HealthStatus)
$json = ConvertTo-Json -InputObject $disks -Compress -Depth 3
[Console]::Out.WriteLine($json)
"#;

    let output = Command::new("powershell")
          .creation_flags(0x0800_0000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script
        ])
        .output();

    let output = match output {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            let path = std::env::temp_dir().join("HFix_Hardware_Error.log");
            let message = format!(
                "PowerShell exit code: {:?}\nSTDERR:\n{}\nSTDOUT:\n{}",
                o.status.code(),
                String::from_utf8_lossy(&o.stderr),
                String::from_utf8_lossy(&o.stdout)
            );
            let _ = std::fs::write(path, message);
            return fallback_scan();
        }
        Err(e) => {
            let path = std::env::temp_dir().join("HFix_Hardware_Error.log");
            let _ = std::fs::write(path, format!("PowerShell start error: {}", e));
            return fallback_scan();
        }
    };

    let text = String::from_utf8_lossy(&output.stdout);

    let value: serde_json::Value =
        match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                let path = std::env::temp_dir().join("HFix_Hardware_Error.log");
                let message = format!(
                    "JSON parse error: {}\nPowerShell output:\n{}",
                    e,
                    text
                );
                let _ = std::fs::write(path, message);
                return fallback_scan();
            }
        };

    let items = if let Some(array) = value.as_array() {
        array.clone()
    } else {
        vec![value]
    };

    let mut disks = Vec::new();

    for item in items {
        let name = item["FriendlyName"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string();

        let media_type = item["MediaType"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string();

        let size = item["Size"]
            .as_u64()
            .map(|n| crate::fb(n as f64))
            .unwrap_or_else(|| "-".to_string());

        let health = item["HealthStatus"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string();

        disks.push(DiskInfo {
            name,
            media_type,
            size,
            health,
        });
    }

    disks
}


use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct ScanState {
    pub running: bool,
    pub completed: bool,
    pub disks: Vec<DiskInfo>,
    pub error: Option<String>,
}

pub type SharedScan = Arc<Mutex<ScanState>>;

pub fn new_scan() -> SharedScan {
    Arc::new(Mutex::new(ScanState::default()))
}

pub fn start_scan(shared: SharedScan, ctx: eframe::egui::Context) {
    {
        let mut state = match shared.lock() {
            Ok(s) => s,
            Err(_) => return,
        };

        if state.running {
            return;
        }

        state.running = true;
        state.completed = false;
        state.error = None;
    }

    std::thread::spawn(move || {
        let disks = scan();

        if let Ok(mut state) = shared.lock() {
            state.running = false;
            state.completed = true;

            if disks.is_empty() {
                state.error = Some(
                    "Disk bilgileri okunamadı veya disk bulunamadı."
                        .to_string()
                );
            } else {
                state.disks = disks;
                state.error = None;
            }
        }

        ctx.request_repaint();
    });
}


#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HealthLevel {
    Healthy,
    Warning,
    Critical,
    Unknown,
}

pub fn health_level(value: &str) -> HealthLevel {
    match value.trim().to_ascii_lowercase().as_str() {
        "healthy" => HealthLevel::Healthy,
        "warning" => HealthLevel::Warning,
        "unhealthy" => HealthLevel::Critical,
        _ => HealthLevel::Unknown,
    }
}
