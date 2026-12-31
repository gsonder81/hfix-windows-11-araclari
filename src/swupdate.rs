use std::os::windows::process::CommandExt;
use std::process::Command;

pub fn available_updates() -> Result<String, String> {
    let output = Command::new("winget")
        .creation_flags(0x0800_0000)
        .args(["upgrade", "--accept-source-agreements"])
        .output()
        .map_err(|e| format!("winget baslatilamadi: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "winget hata kodu: {:?}",
            output.status.code()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
