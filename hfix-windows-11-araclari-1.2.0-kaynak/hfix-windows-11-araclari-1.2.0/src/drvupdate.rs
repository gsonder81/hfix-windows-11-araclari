//! Surucu guncelleme.
//!
//! Suruculer Windows Update surucu katalogundan, Windows'un kendi Windows Update Agent (WUA)
//! arayuzuyle bulunur ve kurulur. Katalogdaki suruculeri donanim ureticileri hazirlar, Microsoft
//! imzalar. Katalogda olmayan suruculer icin uretici destek sayfasi acilir; rastgele sitelerden
//! indirilen dosyalar kurulmaz.

use crate::lang::t;
use crate::tr;
use crate::win;

#[derive(Clone)]
pub struct Problem {
    pub code: u32,
    pub name: String,
    pub class: String,
    pub maker: String,
}

impl Problem {
    /// Aygit Yoneticisi hata kodunun anlami.
    pub fn reason(&self) -> String {
        match self.code {
            1 => t("Aygıt doğru yapılandırılmamış", "The device is not configured correctly").into(),
            3 => t("Bellek ya da sürücü sorunu", "Memory or driver problem").into(),
            10 => t("Aygıt başlatılamıyor", "The device cannot start").into(),
            12 => t("Kaynak çakışması", "Resource conflict").into(),
            14 => t("Yeniden başlatma gerekiyor", "A restart is needed").into(),
            18 => t("Sürücü yeniden yüklenmeli", "The driver must be reinstalled").into(),
            19 => t("Kayıt defteri bilgisi bozuk", "The registry information is damaged").into(),
            28 => t("Sürücü yüklü değil", "No driver is installed").into(),
            31 => t("Sürücü yüklenemedi", "The driver could not load").into(),
            37 => t("Sürücü başlatılamadı", "The driver failed to initialize").into(),
            39 => t("Sürücü dosyası eksik ya da bozuk", "The driver file is missing or damaged").into(),
            43 => t("Aygıt bir sorun bildirdi", "The device reported a problem").into(),
            52 => t("Sürücü imzası doğrulanamadı", "The driver signature could not be verified").into(),
            n => tr!("Hata kodu {}", "Error code {}", n),
        }
    }
}

#[derive(Clone)]
pub struct Update {
    pub id: String,
    pub title: String,
    pub maker: String,
    pub class: String,
    pub date: String,
    pub mb: String,
    pub on: bool,
}

#[derive(Clone, Default)]
pub struct Machine {
    pub maker: String,
    pub model: String,
}

pub struct InstallReport {
    pub ok: usize,
    pub failed: Vec<String>,
    pub reboot: bool,
}

// ------------------------------------------------------------------ PowerShell

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for c in data.chunks(3) {
        let b1 = if c.len() > 1 { c[1] as u32 } else { 0 };
        let b2 = if c.len() > 2 { c[2] as u32 } else { 0 };
        let n = ((c[0] as u32) << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Betigi -EncodedCommand ile calistirir: tirnak / kacis sorunu olmaz. Cikti UTF-8'dir.
fn ps(script: &str) -> Option<(i32, String)> {
    let full = format!(
        "$ProgressPreference='SilentlyContinue'\n\
         [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false\n{script}"
    );
    let mut bytes = Vec::with_capacity(full.len() * 2);
    for u in full.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let encoded = base64(&bytes);
    win::run_code(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-EncodedCommand", encoded.as_str()],
    )
}

fn lines(out: &str) -> impl Iterator<Item = &str> {
    out.lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}'))
        .filter(|l| !l.is_empty())
}

// ------------------------------------------------------------------ tarama

/// Windows'un sorun bildirdigi aygitlar (surucusu eksik / hatali). Elle kapatilmis aygitlar
/// (hata kodu 22) listelenmez.
pub fn problems() -> Vec<Problem> {
    let script = "Get-CimInstance Win32_PnPEntity | Where-Object { $_.ConfigManagerErrorCode -ne 0 -and $_.ConfigManagerErrorCode -ne 22 } | ForEach-Object { '{0}|{1}|{2}|{3}' -f $_.ConfigManagerErrorCode, ($_.Name -replace '\\|','/'), $_.PNPClass, ($_.Manufacturer -replace '\\|','/') }";
    let Some((_, out)) = ps(script) else {
        return Vec::new();
    };
    lines(&out)
        .filter_map(|l| {
            let mut p = l.splitn(4, '|');
            let code = p.next()?.trim().parse::<u32>().ok()?;
            Some(Problem {
                code,
                name: p.next().unwrap_or("").trim().to_string(),
                class: p.next().unwrap_or("").trim().to_string(),
                maker: p.next().unwrap_or("").trim().to_string(),
            })
        })
        .collect()
}

/// Windows Update surucu katalogunda kurulu olmayan (yeni ya da eksik) suruculer.
pub fn search() -> Result<Vec<Update>, String> {
    let script = "$ErrorActionPreference='Stop'\n\
try {\n\
  $s = New-Object -ComObject Microsoft.Update.Session\n\
  $r = $s.CreateUpdateSearcher().Search(\"IsInstalled=0 and Type='Driver' and IsHidden=0\")\n\
  foreach ($u in $r.Updates) {\n\
    $d = ''; try { $d = ([datetime]$u.DriverVerDate).ToString('yyyy-MM-dd') } catch {}\n\
    $m = ''; try { $m = [string]([math]::Round($u.MaxDownloadSize / 1MB, 1)) } catch {}\n\
    '{0}|{1}|{2}|{3}|{4}|{5}' -f $u.Identity.UpdateID, ($u.Title -replace '\\|','/'), ($u.DriverManufacturer -replace '\\|','/'), $u.DriverClass, $d, $m\n\
  }\n\
} catch { 'ERR|' + $_.Exception.Message; exit 1 }";
    let Some((code, out)) = ps(script) else {
        return Err("powershell".into());
    };
    if let Some(e) = lines(&out).find_map(|l| l.strip_prefix("ERR|")) {
        return Err(e.chars().take(160).collect());
    }
    if code != 0 {
        return Err(format!("{code:#X}"));
    }
    Ok(lines(&out)
        .filter_map(|l| {
            let mut p = l.splitn(6, '|');
            let id = p.next()?.trim().to_string();
            if !valid_guid(&id) {
                return None;
            }
            Some(Update {
                id,
                title: p.next().unwrap_or("").trim().to_string(),
                maker: p.next().unwrap_or("").trim().to_string(),
                class: p.next().unwrap_or("").trim().to_string(),
                date: p.next().unwrap_or("").trim().to_string(),
                mb: p.next().unwrap_or("").trim().to_string(),
                on: true,
            })
        })
        .collect())
}

fn valid_guid(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Bilgisayarin uretici ve model adi.
pub fn machine() -> Machine {
    let script = "$c = Get-CimInstance Win32_ComputerSystem; ($c.Manufacturer + '|' + $c.Model)";
    let Some((_, out)) = ps(script) else {
        return Machine::default();
    };
    let l = lines(&out).next().unwrap_or("");
    let (a, b) = l.split_once('|').unwrap_or((l, ""));
    Machine {
        maker: a.trim().to_string(),
        model: b.trim().to_string(),
    }
}

// ------------------------------------------------------------------ kurulum

/// Secilen suruculeri indirir ve kurar (yonetici gerekir).
pub fn install(ids: &[String]) -> Result<InstallReport, String> {
    if ids.is_empty() || ids.iter().any(|i| !valid_guid(i)) {
        return Err("id".into());
    }
    let list: Vec<String> = ids.iter().map(|i| format!("'{i}'")).collect();
    let script = format!(
        "$ErrorActionPreference='Stop'\n\
try {{\n\
  $ids = @({})\n\
  $s = New-Object -ComObject Microsoft.Update.Session\n\
  $r = $s.CreateUpdateSearcher().Search(\"IsInstalled=0 and Type='Driver' and IsHidden=0\")\n\
  $c = New-Object -ComObject Microsoft.Update.UpdateColl\n\
  foreach ($u in $r.Updates) {{ if ($ids -contains $u.Identity.UpdateID) {{ if (-not $u.EulaAccepted) {{ $u.AcceptEula() }}; [void]$c.Add($u) }} }}\n\
  if ($c.Count -eq 0) {{ 'ERR|none'; exit 1 }}\n\
  $d = $s.CreateUpdateDownloader(); $d.Updates = $c; [void]$d.Download()\n\
  $i = $s.CreateUpdateInstaller(); $i.Updates = $c; $res = $i.Install()\n\
  for ($k = 0; $k -lt $c.Count; $k++) {{ 'RES|{{0}}|{{1}}' -f $res.GetUpdateResult($k).ResultCode, ($c.Item($k).Title -replace '\\|','/') }}\n\
  'REBOOT|' + $res.RebootRequired\n\
}} catch {{ 'ERR|' + $_.Exception.Message; exit 1 }}",
        list.join(",")
    );
    let Some((_, out)) = ps(&script) else {
        return Err("powershell".into());
    };
    if let Some(e) = lines(&out).find_map(|l| l.strip_prefix("ERR|")) {
        return Err(e.chars().take(160).collect());
    }
    let mut rep = InstallReport {
        ok: 0,
        failed: Vec::new(),
        reboot: false,
    };
    for l in lines(&out) {
        if let Some(r) = l.strip_prefix("RES|") {
            let (code, title) = r.split_once('|').unwrap_or((r, ""));
            // 2: basarili, 3: uyarilarla basarili.
            if matches!(code.trim(), "2" | "3") {
                rep.ok += 1;
            } else {
                rep.failed.push(title.to_string());
            }
        } else if let Some(r) = l.strip_prefix("REBOOT|") {
            rep.reboot = r.trim().eq_ignore_ascii_case("true");
        }
    }
    Ok(rep)
}

// ------------------------------------------------------------------ uretici sayfalari

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Bilgisayar ureticisinin surucu / destek sayfasi. Tanimlanamazsa uretici + model icin web aramasi.
pub fn maker_page(m: &Machine) -> Option<String> {
    let name = m.maker.to_lowercase();
    let known: [(&str, &str); 13] = [
        ("dell", "https://www.dell.com/support/home/"),
        ("hewlett", "https://support.hp.com/drivers"),
        ("hp", "https://support.hp.com/drivers"),
        ("lenovo", "https://support.lenovo.com/"),
        ("asus", "https://www.asus.com/support/"),
        ("acer", "https://www.acer.com/support"),
        ("micro-star", "https://www.msi.com/support"),
        ("msi", "https://www.msi.com/support"),
        ("gigabyte", "https://www.gigabyte.com/Support"),
        ("samsung", "https://www.samsung.com/support/"),
        ("microsoft", "https://support.microsoft.com/surface"),
        ("casper", "https://www.casper.com.tr/"),
        ("monster", "https://www.monsternotebook.com.tr/"),
    ];
    for (key, url) in known {
        // "hp" gibi kisa adlar baska kelimelerin icinde gecmesin diye ayri sozcuk aranir.
        let hit = if key.len() <= 3 {
            name.split(|c: char| !c.is_alphanumeric()).any(|w| w == key)
        } else {
            name.contains(key)
        };
        if hit {
            return Some(url.to_string());
        }
    }
    if m.maker.is_empty() && m.model.is_empty() {
        return None;
    }
    Some(format!(
        "https://www.google.com/search?q={}",
        url_encode(&format!("{} {} drivers", m.maker, m.model))
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_vectors() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
    }

    #[test]
    fn guid_check() {
        assert!(valid_guid("0f3a9c1e-1b2c-4d5e-8f90-123456789abc"));
        assert!(!valid_guid("x'; Remove-Item"));
        assert!(!valid_guid(""));
    }

    #[test]
    fn maker_urls() {
        let m = |s: &str| Machine { maker: s.into(), model: "X1".into() };
        assert!(maker_page(&m("LENOVO")).unwrap().contains("lenovo"));
        assert!(maker_page(&m("HP")).unwrap().contains("hp.com"));
        assert!(maker_page(&m("ASUSTeK COMPUTER INC.")).unwrap().contains("asus"));
        assert!(maker_page(&m("Unknown Corp")).unwrap().contains("google.com/search"));
        assert!(maker_page(&Machine::default()).is_none());
    }
}
