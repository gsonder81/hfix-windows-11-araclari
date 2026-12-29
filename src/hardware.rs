use std::process::Command;

#[derive(Clone, Default)]
pub struct DiskInfo {
    pub name: String,
    pub media_type: String,
    pub size: String,
    pub health: String,
}

pub fn scan() -> Vec<DiskInfo> {
    let script = r#"
Get-PhysicalDisk |
Select-Object FriendlyName, MediaType, Size, HealthStatus |
ConvertTo-Json -Compress
"#;

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script
        ])
        .output();

    let output = match output {
        Ok(o) if o.status.success() => o,
        _ => return Vec::new(),
    };

    let text = String::from_utf8_lossy(&output.stdout);

    let value: serde_json::Value =
        match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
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
