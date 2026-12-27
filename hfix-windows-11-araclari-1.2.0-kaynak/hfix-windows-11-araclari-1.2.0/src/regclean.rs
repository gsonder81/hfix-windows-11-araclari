//! Kayit defteri temizligi.
//!
//! Yalnizca "yetim" kayitlar bulunur: gosterdigi dosya diskten silinmis olan kayitlar. Bunlarin
//! silinmesi Windows'u ya da kurulu programlari etkilemez. Bulunan her kayit silinmeden once
//! `regyedek\<tarih>\NNNN.reg` dosyasina yedeklenir; yedek `reg import` ile geri yuklenebilir.
//!
//! Bilerek taranmayanlar: dosya iliskilendirmeleri, COM / CLSID kayitlari, servisler, surucu ve
//! sistem anahtarlari, Windows Installer (MSI) kayitlari, Microsoft yayincili kayitlar ve
//! `\Windows\` klasorundeki dosyalara giden her kayit.

use crate::lang::t;
use crate::reg::{self, Key, HKCU, HKLM};
use crate::win;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Program Ekle / Kaldir listesinde kalmis, kaldiricisi silinmis program.
    Uninstall,
    /// "App Paths" kaydi: calistirilacak dosya yok.
    AppPath,
    /// Windows acilisinda calisacak diye kayitli ama dosyasi olmayan program.
    Startup,
    /// Paylasilan DLL sayac kaydi: dosya yok.
    SharedDll,
    /// Silinmis programlarin ad / yayinci onbellegi.
    MuiCache,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Uninstall,
        Kind::AppPath,
        Kind::Startup,
        Kind::SharedDll,
        Kind::MuiCache,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Kind::Uninstall => t("Kaldırılmış programların kalıntıları", "Leftovers of removed programs"),
            Kind::AppPath => t("Eksik program yolları", "Missing program paths"),
            Kind::Startup => t("Eksik başlangıç kayıtları", "Missing startup entries"),
            Kind::SharedDll => t("Eksik paylaşılan DLL kayıtları", "Missing shared DLL entries"),
            Kind::MuiCache => t("Eski program adı önbelleği", "Old program name cache"),
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Kind::Uninstall => t(
                "Program listesinde görünen ama kaldırıcısı ve klasörü silinmiş programlar.",
                "Entries in the program list whose uninstaller and folder no longer exist.",
            ),
            Kind::AppPath => t(
                "Çalıştırılacak dosyası silinmiş \"App Paths\" kayıtları.",
                "\"App Paths\" entries whose program file has been deleted.",
            ),
            Kind::Startup => t(
                "Windows ile açılması istenen ama dosyası silinmiş programlar.",
                "Programs set to start with Windows whose file has been deleted.",
            ),
            Kind::SharedDll => t(
                "Dosyası silinmiş paylaşılan DLL sayaç kayıtları.",
                "Shared DLL counters whose file has been deleted.",
            ),
            Kind::MuiCache => t(
                "Artık var olmayan programların görünen ad önbelleği.",
                "Cached display names of programs that no longer exist.",
            ),
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Kind::Uninstall => t("Program kalıntısı", "Program leftover"),
            Kind::AppPath => t("Program yolu", "Program path"),
            Kind::Startup => t("Başlangıç", "Startup"),
            Kind::SharedDll => t("Paylaşılan DLL", "Shared DLL"),
            Kind::MuiCache => t("Ad önbelleği", "Name cache"),
        }
    }
}

#[derive(Clone)]
pub struct Issue {
    pub kind: Kind,
    pub root: isize,
    pub key: String,
    /// Bos: anahtarin kendisi silinir. Dolu: yalnizca bu degerler silinir.
    pub values: Vec<String>,
    /// Listede gosterilen ad.
    pub name: String,
    /// Diskte bulunamayan dosya.
    pub missing: String,
    pub on: bool,
}

impl Issue {
    /// `HKEY_LOCAL_MACHINE\...` biciminde tam yol.
    pub fn full_path(&self) -> String {
        format!("{}\\{}", root_name(self.root), self.key)
    }
}

fn root_name(root: isize) -> &'static str {
    if root == HKLM {
        "HKEY_LOCAL_MACHINE"
    } else {
        "HKEY_CURRENT_USER"
    }
}

// ------------------------------------------------------------------ yol denetimi

#[link(name = "kernel32")]
extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
}

const DRIVE_FIXED: u32 = 3;

/// Dosya uzantilari: kayit degerinden calistirilan dosyayi ayiklamak icin.
const EXTS: [&str; 8] = [".exe", ".bat", ".cmd", ".com", ".scr", ".msc", ".cpl", ".dll"];

fn is_abs(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 4 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// "\"C:\\x\\a.exe\" /arg" ya da "C:\\x y\\a.exe /arg" gibi komuttan dosya yolunu ayiklar.
/// Mutlak (surucu harfli) bir dosya yolu bulunamazsa None doner: bu durumda kayit asla sorunlu
/// sayilmaz.
pub fn exe_target(cmd: &str) -> Option<String> {
    let expanded = reg::expand_env(cmd.trim());
    let s = expanded.trim();
    if s.is_empty() {
        return None;
    }
    let path: String = if let Some(rest) = s.strip_prefix('"') {
        rest.split('"').next()?.trim().to_string()
    } else {
        let low = s.to_ascii_lowercase();
        let mut best: Option<usize> = None;
        for ext in EXTS {
            for (i, _) in low.match_indices(ext) {
                let after = &low[i + ext.len()..];
                let ok = after.is_empty() || after.starts_with(' ') || after.starts_with(',') || after.starts_with('\t');
                if ok {
                    let end = i + ext.len();
                    if best.map_or(true, |b| end < b) {
                        best = Some(end);
                    }
                    break;
                }
            }
        }
        s[..best?].to_string()
    };
    let low = path.to_ascii_lowercase();
    if !EXTS.iter().any(|e| low.ends_with(*e)) || path.contains('%') || !is_abs(&path) {
        return None;
    }
    Some(path)
}

/// Dosya / klasor kesinlikle yoksa true. Emin olunamayan her durumda (cikarilabilir disk,
/// erisim reddi, Windows klasoru, makul olmayan yol) false doner.
pub fn is_missing(p: &str) -> bool {
    if !is_abs(p) || p.contains('%') {
        return false;
    }
    let low = p.to_ascii_lowercase();
    if low.contains("\\windows\\") || low.contains("\\$recycle") || low.contains("\\windowsapps\\") {
        return false;
    }
    // Yalnizca sabit diskler: cikarilmis USB / ag diski yuzunden kayit sorunlu sayilmaz.
    let root: Vec<u16> = format!("{}:\\", &p[..1]).encode_utf16().chain(std::iter::once(0)).collect();
    if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
        return false;
    }
    match fs::metadata(p) {
        Ok(_) => false,
        // 2: dosya yok, 3: yol yok. Baska her hata (erisim reddi vb.) "var olabilir" demektir.
        Err(e) => matches!(e.raw_os_error(), Some(2) | Some(3)),
    }
}

fn file_name(p: &str) -> String {
    p.rsplit('\\').next().unwrap_or(p).to_string()
}

// ------------------------------------------------------------------ tarama

const UNINSTALL: [(isize, &str); 3] = [
    (HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKLM, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKCU, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
];
const APP_PATHS: [(isize, &str); 3] = [
    (HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths"),
    (HKLM, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths"),
    (HKCU, r"Software\Microsoft\Windows\CurrentVersion\App Paths"),
];
const RUN: [(isize, &str); 3] = [
    (HKCU, r"Software\Microsoft\Windows\CurrentVersion\Run"),
    (HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
    (HKLM, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
];
const SHARED_DLLS: [(isize, &str); 2] = [
    (HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\SharedDLLs"),
    (HKLM, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\SharedDLLs"),
];
const MUI_CACHE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

/// Tum kategorileri tarar. Hicbir sey degistirmez.
pub fn scan() -> Vec<Issue> {
    let mut out = Vec::new();
    scan_uninstall(&mut out);
    scan_app_paths(&mut out);
    scan_startup(&mut out);
    scan_shared_dlls(&mut out);
    scan_mui_cache(&mut out);
    out
}

fn scan_uninstall(out: &mut Vec<Issue>) {
    for (root, base) in UNINSTALL {
        let Some(k) = Key::open(root, base, false) else {
            continue;
        };
        for sub in k.subkeys() {
            let path = format!("{base}\\{sub}");
            let Some(p) = Key::open(root, &path, false) else {
                continue;
            };
            // MSI kayitlarini Windows Installer yonetir; gizli / alt bilesen kayitlarina dokunulmaz.
            if p.get_u32("WindowsInstaller") == Some(1)
                || p.get_u32("SystemComponent") == Some(1)
                || p.get_str("ParentKeyName").is_some()
            {
                continue;
            }
            let Some(name) = p.get_str("DisplayName").filter(|n| !n.trim().is_empty()) else {
                continue;
            };
            let publisher = p.get_str("Publisher").unwrap_or_default().to_lowercase();
            if publisher.contains("microsoft") {
                continue;
            }
            let Some(exe) = p.get_str("UninstallString").and_then(|u| exe_target(&u)) else {
                continue;
            };
            if !is_missing(&exe) {
                continue;
            }
            // Program klasoru hala duruyorsa program silinmemis olabilir: dokunma.
            let loc = p.get_str("InstallLocation").unwrap_or_default();
            let loc = reg::expand_env(loc.trim().trim_matches('"'));
            let loc = loc.trim_end_matches('\\');
            if !loc.is_empty() && !is_missing(loc) {
                continue;
            }
            out.push(Issue {
                kind: Kind::Uninstall,
                root,
                key: path,
                values: Vec::new(),
                name,
                missing: exe,
                on: true,
            });
        }
    }
}

fn scan_app_paths(out: &mut Vec<Issue>) {
    for (root, base) in APP_PATHS {
        let Some(k) = Key::open(root, base, false) else {
            continue;
        };
        for sub in k.subkeys() {
            let path = format!("{base}\\{sub}");
            let Some(p) = Key::open(root, &path, false) else {
                continue;
            };
            let Some(exe) = p.get_str("").and_then(|d| exe_target(&d)) else {
                continue;
            };
            if is_missing(&exe) {
                out.push(Issue {
                    kind: Kind::AppPath,
                    root,
                    key: path,
                    values: Vec::new(),
                    name: sub,
                    missing: exe,
                    on: true,
                });
            }
        }
    }
}

fn scan_startup(out: &mut Vec<Issue>) {
    for (root, base) in RUN {
        let Some(k) = Key::open(root, base, false) else {
            continue;
        };
        for (name, ty, data) in k.values() {
            if ty != 1 && ty != 2 {
                continue;
            }
            let Some(exe) = exe_target(&reg::to_string(&data)) else {
                continue;
            };
            if is_missing(&exe) {
                out.push(Issue {
                    kind: Kind::Startup,
                    root,
                    key: base.to_string(),
                    values: vec![name.clone()],
                    name,
                    missing: exe,
                    on: true,
                });
            }
        }
    }
}

fn scan_shared_dlls(out: &mut Vec<Issue>) {
    for (root, base) in SHARED_DLLS {
        let Some(k) = Key::open(root, base, false) else {
            continue;
        };
        for (name, ty, _) in k.values() {
            if ty != 4 || name.is_empty() {
                continue;
            }
            let path = reg::expand_env(&name);
            if is_missing(&path) {
                out.push(Issue {
                    kind: Kind::SharedDll,
                    root,
                    key: base.to_string(),
                    values: vec![name.clone()],
                    name: file_name(&path),
                    missing: path,
                    on: true,
                });
            }
        }
    }
}

fn scan_mui_cache(out: &mut Vec<Issue>) {
    let Some(k) = Key::open(HKCU, MUI_CACHE, false) else {
        return;
    };
    // Ayni programin iki degeri (.FriendlyAppName, .ApplicationCompany) tek satirda toplanir.
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for (name, _, _) in k.values() {
        let low = name.to_ascii_lowercase();
        let mut cut = None;
        for suffix in [".friendlyappname", ".applicationcompany"] {
            if low.ends_with(suffix) {
                cut = Some(name.len() - suffix.len());
                break;
            }
        }
        let Some(cut) = cut else {
            continue;
        };
        let path = name[..cut].to_string();
        if !is_missing(&path) {
            continue;
        }
        match groups.iter_mut().find(|g| g.0.eq_ignore_ascii_case(&path)) {
            Some(g) => g.1.push(name),
            None => groups.push((path, vec![name])),
        }
    }
    for (path, values) in groups {
        out.push(Issue {
            kind: Kind::MuiCache,
            root: HKCU,
            key: MUI_CACHE.to_string(),
            values,
            name: file_name(&path),
            missing: path,
            on: true,
        });
    }
}

// ------------------------------------------------------------------ yedek ve silme

pub struct Outcome {
    pub removed: usize,
    pub failed: usize,
    pub backup: Option<PathBuf>,
}

fn backup_root() -> Option<PathBuf> {
    Some(crate::cfg::dir()?.join("regyedek"))
}

/// UTC "YYYYMMDD-HHMMSS" (klasor adi; siralanabilir).
fn stamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// .reg dosyasi UTF-16 LE (BOM'lu) olmalidir.
fn write_reg(path: &Path, text: &str) -> bool {
    let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    fs::write(path, bytes).is_ok()
}

/// Silinecek degerlerin .reg metni; hicbiri okunamazsa None.
fn values_reg_text(it: &Issue) -> Option<String> {
    let k = Key::open(it.root, &it.key, false)?;
    let mut s = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    s += &format!("[{}]\r\n", it.full_path());
    let mut any = false;
    for v in &it.values {
        let Some((ty, data)) = k.get(v) else {
            continue;
        };
        any = true;
        let hex: Vec<String> = data.iter().map(|b| format!("{b:02x}")).collect();
        let name = if v.is_empty() {
            "@".to_string()
        } else {
            format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
        };
        if ty == 3 {
            s += &format!("{name}=hex:{}\r\n", hex.join(","));
        } else {
            s += &format!("{name}=hex({ty:x}):{}\r\n", hex.join(","));
        }
    }
    any.then_some(s)
}

fn backup(it: &Issue, file: &Path) -> bool {
    if it.values.is_empty() {
        let Some(f) = file.to_str() else {
            return false;
        };
        let full = it.full_path();
        win::run_status("reg", &["export", full.as_str(), f, "/y"]) && file.exists()
    } else {
        values_reg_text(it).map_or(false, |text| write_reg(file, &text))
    }
}

fn remove(it: &Issue) -> bool {
    if it.values.is_empty() {
        return Key::delete_tree(it.root, &it.key);
    }
    let Some(k) = Key::open(it.root, &it.key, true) else {
        return false;
    };
    let mut ok = true;
    for v in &it.values {
        ok &= k.delete_value(v) || k.get(v).is_none();
    }
    ok
}

/// Verilen kayitlari once yedekler, sonra siler. Yedegi alinamayan kayit silinmez.
pub fn apply(issues: &[Issue]) -> Outcome {
    let mut out = Outcome {
        removed: 0,
        failed: 0,
        backup: None,
    };
    let Some(dir) = backup_root().map(|r| r.join(stamp())) else {
        out.failed = issues.len();
        return out;
    };
    if fs::create_dir_all(&dir).is_err() {
        out.failed = issues.len();
        return out;
    }
    for (n, it) in issues.iter().enumerate() {
        let file = dir.join(format!("{:04}.reg", n + 1));
        if !backup(it, &file) {
            out.failed += 1;
            continue;
        }
        if remove(it) {
            out.removed += 1;
        } else {
            out.failed += 1;
            let _ = fs::remove_file(&file);
        }
    }
    if out.removed > 0 {
        out.backup = Some(dir);
    } else {
        let _ = fs::remove_dir(&dir);
    }
    out
}

pub fn backup_dir() -> Option<PathBuf> {
    backup_root()
}

/// En son alinan yedek klasoru.
pub fn latest_backup() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(backup_root()?)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.pop()
}

/// Yedek klasorundeki tum .reg dosyalarini geri yukler. (basarili, toplam) doner; hepsi
/// basariliysa klasor silinir.
pub fn restore(dir: &Path) -> (usize, usize) {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().map_or(false, |x| x.eq_ignore_ascii_case("reg")))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let total = files.len();
    let mut ok = 0;
    for f in &files {
        if let Some(s) = f.to_str() {
            if win::run_status("reg", &["import", s]) {
                ok += 1;
            }
        }
    }
    if ok == total && total > 0 {
        let _ = fs::remove_dir_all(dir);
    }
    (ok, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_from_commands() {
        assert_eq!(exe_target(r#""C:\Tools\a b\x.exe" /s"#).as_deref(), Some(r"C:\Tools\a b\x.exe"));
        assert_eq!(exe_target(r"C:\Program Files\X\x.exe /silent").as_deref(), Some(r"C:\Program Files\X\x.exe"));
        assert_eq!(exe_target(r"C:\X\u.exe").as_deref(), Some(r"C:\X\u.exe"));
        assert_eq!(exe_target(r"MsiExec.exe /X{ABC}"), None);
        assert_eq!(exe_target(r"rundll32.exe shell32.dll,Foo"), None);
        assert_eq!(exe_target(r"C:\X\folder"), None);
        assert_eq!(exe_target(""), None);
    }

    #[test]
    fn stamp_shape() {
        let s = stamp();
        assert_eq!(s.len(), 15);
        assert_eq!(&s[8..9], "-");
    }

    #[test]
    fn windows_dir_is_never_missing() {
        assert!(!is_missing(r"C:\Windows\System32\nonexistent.dll"));
        assert!(!is_missing("relative.exe"));
    }
}
