use std::os::windows::process::CommandExt;
use std::process::Command;

pub fn installed_drivers() -> Result<String, String> {
    let output = Command::new("pnputil")
        .creation_flags(0x0800_0000)
        .args(["/enum-drivers"])
        .output()
        .map_err(|e| format!("pnputil baslatilamadi: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "pnputil hata kodu: {:?}",
            output.status.code()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
