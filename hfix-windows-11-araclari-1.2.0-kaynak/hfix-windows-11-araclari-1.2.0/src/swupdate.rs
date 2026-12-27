//! Yazilim guncelleme: Windows'un resmi paket yoneticisi `winget` ile.
//!
//! winget, her programin yayincisinin kendi indirme adresini ve dosya ozetini (SHA-256) iceren
//! bildirimlerle calisir; indirilen kurucu ozeti tutmuyorsa kurulmaz. Yalnizca winget deposunda
//! bulunan programlar guncellenebilir; depoda olmayan programlar listede gorunmez.

use crate::win;

#[derive(Clone, PartialEq)]
pub enum Status {
    Idle,
    Working,
    Done,
    Failed(String),
}

#[derive(Clone)]
pub struct Pkg {
    pub name: String,
    pub id: String,
    pub version: String,
    pub available: String,
    pub source: String,
    pub on: bool,
    pub status: Status,
}

/// winget kurulu ve calisiyor mu?
pub fn available() -> bool {
    win::run_code("winget", &["--version"]).map_or(false, |(code, _)| code == 0)
}

/// Guncellemesi olan programlari listeler. winget calistirilamazsa Err doner.
pub fn scan() -> Result<Vec<Pkg>, String> {
    let Some((_, out)) = win::run_code("winget", &["upgrade", "--accept-source-agreements"]) else {
        return Err("winget".into());
    };
    Ok(parse(&out))
}

fn looks_like_version(s: &str) -> bool {
    let s = s.strip_prefix('v').unwrap_or(s);
    s.chars().next().map_or(false, |c| c.is_ascii_digit())
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

fn valid_source(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `winget upgrade` tablosunu ayristirir. Basliklar Windows diline gore degistigi icin sutunlar
/// basliga degil, satirin sagindan sola dogru ayristirilir: [Kaynak] Mevcut-surum Yeni-surum Kimlik
/// ve solda kalan Ad.
pub fn parse(out: &str) -> Vec<Pkg> {
    let mut res = Vec::new();
    let mut in_table = false;
    for raw in out.lines() {
        // Ilerleme animasyonu ayni satira \r ile yazilir: yalnizca son parca gercek metindir.
        let line = raw.rsplit('\r').next().unwrap_or(raw).trim().trim_start_matches('\u{feff}');
        if !in_table {
            if line.len() >= 10 && line.chars().all(|c| c == '-') {
                in_table = true;
            }
            continue;
        }
        if line.is_empty() {
            break;
        }
        if let Some(p) = parse_row(line) {
            res.push(p);
        }
    }
    res
}

fn parse_row(line: &str) -> Option<Pkg> {
    let t: Vec<&str> = line.split_whitespace().collect();
    if t.len() < 4 {
        return None;
    }
    // Yeni surum: sagdan ilk, rakamla baslayan parca. Ondan sonrakiler kaynaktir (en fazla bir).
    let av = t.iter().rposition(|x| looks_like_version(x))?;
    if t.len() - av - 1 > 1 || av < 2 {
        return None;
    }
    let source = t.get(av + 1).copied().unwrap_or("");
    if !valid_source(source) {
        return None;
    }
    // Mevcut surum: "Unknown" da olabilir; "< 1.2" gibi onekli yazilirsa onek de alinir.
    let mut ver_idx = av - 1;
    let mut version = t[ver_idx].to_string();
    if ver_idx >= 1 && (t[ver_idx - 1] == "<" || t[ver_idx - 1] == ">") {
        version = format!("{} {}", t[ver_idx - 1], version);
        ver_idx -= 1;
    }
    if ver_idx < 1 {
        return None;
    }
    let id = t[ver_idx - 1];
    if !valid_id(id) || ver_idx < 2 {
        return None;
    }
    let name = t[..ver_idx - 1].join(" ");
    if name.is_empty() {
        return None;
    }
    Some(Pkg {
        name,
        id: id.to_string(),
        version,
        available: t[av].to_string(),
        source: source.to_string(),
        on: true,
        status: Status::Idle,
    })
}

/// Tek programi sessizce gunceller.
pub fn upgrade(p: &Pkg) -> Result<(), String> {
    if !valid_id(&p.id) {
        return Err("id".into());
    }
    let mut args: Vec<&str> = vec![
        "upgrade",
        "--id",
        p.id.as_str(),
        "--exact",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ];
    if !p.source.is_empty() && valid_source(&p.source) {
        args.push("--source");
        args.push(p.source.as_str());
    }
    match win::run_code("winget", &args) {
        None => Err("winget".into()),
        Some((0, _)) => Ok(()),
        Some((code, out)) => {
            let last = out
                .lines()
                .rev()
                .map(|l| l.rsplit('\r').next().unwrap_or(l).trim())
                .find(|l| l.chars().count() > 3)
                .unwrap_or("");
            let last: String = last.chars().take(120).collect();
            Err(format!("{:#X} {}", code as u32, last).trim().to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_english_table() {
        let out = "   - \r   \\ \r\nName                      Id                      Version   Available Source\r\n\
-------------------------------------------------------------------------------\r\n\
Mozilla Firefox (x64 tr)  Mozilla.Firefox         120.0     121.0     winget\r\n\
7-Zip 23.01 (x64)         7zip.7zip               23.01     24.08     winget\r\n\
Some App                  Vendor.SomeApp          < 2.0.1   2.1.0     winget\r\n\
Unknown Thing             Vendor.Unknown          Unknown   3.0       winget\r\n\
Store App                 9NBLGGH4NNS1            1.0.0.0   1.2.0.0   msstore\r\n\
4 upgrades available.\r\n";
        let l = parse(out);
        assert_eq!(l.len(), 5);
        assert_eq!(l[0].name, "Mozilla Firefox (x64 tr)");
        assert_eq!(l[0].id, "Mozilla.Firefox");
        assert_eq!(l[0].version, "120.0");
        assert_eq!(l[0].available, "121.0");
        assert_eq!(l[0].source, "winget");
        assert_eq!(l[2].version, "< 2.0.1");
        assert_eq!(l[3].version, "Unknown");
        assert_eq!(l[4].source, "msstore");
    }

    #[test]
    fn stops_at_blank_line_and_ignores_garbage() {
        let out = "Name Id Version Available Source\n----------------------------\n\
A B  A.B  1.0  2.0  winget\n\nThe following packages have an upgrade available, but require explicit targeting:\nX Y.Z 1 winget\n";
        let l = parse(out);
        assert_eq!(l.len(), 1);
        assert_eq!(parse("No installed package found matching input criteria.").len(), 0);
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(!valid_id("a b"));
        assert!(!valid_id("a;b"));
        assert!(valid_id("Microsoft.VCRedist.2015+.x64"));
    }
}
