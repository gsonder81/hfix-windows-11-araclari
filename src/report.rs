use crate::{fb, rate, Snapshot};

pub fn create(s: &Snapshot) -> Result<String, String> {
    let mut text = String::new();

    text.push_str("HFIX WINDOWS SISTEM RAPORU\n");
    text.push_str("=========================\n\n");

    text.push_str(&format!(
        "HFix Surumu: {}\n",
        env!("CARGO_PKG_VERSION")
    ));

    text.push_str(&format!(
        "CPU Kullanimi: {:.1}%\n",
        s.cpu
    ));

    text.push_str(&format!(
        "CPU Frekansi: {} MHz\n",
        s.freq
    ));

    text.push_str(&format!(
        "RAM Kullanimi: {} / {}\n",
        fb(s.mem_used as f64),
        fb(s.mem_total as f64)
    ));

    text.push_str(&format!(
        "RAM Bos: {}\n",
        fb(s.mem_avail as f64)
    ));

    text.push_str(&format!(
        "Ag Indirme: {}\n",
        rate(s.net_down)
    ));

    text.push_str(&format!(
        "Ag Yukleme: {}\n",
        rate(s.net_up)
    ));

    text.push_str(&format!(
        "Supheli Surecler: {}\n",
        s.suspicious
    ));

    text.push_str(&format!(
        "Imzasiz Surecler: {}\n",
        s.unsigned
    ));

    text.push_str(&format!(
        "Yonetici Yetkisi: {}\n",
        if s.admin { "Evet" } else { "Hayir" }
    ));


    let info = crate::systeminfo::collect();

    text.push_str("\nSISTEM BILGILERI\n");

    text.push_str(&format!(
        "Windows: {}\n",
        info.windows
    ));

    text.push_str(&format!(
        "Islemci: {}\n",
        info.cpu
    ));

    text.push_str(&format!(
        "Mimari: {}\n",
        info.architecture
    ));

    text.push_str(&format!(
        "Ekran Karti: {}\n",
        s.gpu
    ));

    text.push_str("\nDISKLER\n");

    for (name, total, free) in crate::clean::drives() {
        text.push_str(&format!(
            "{} | Toplam: {} | Bos: {}\n",
            name,
            fb(total as f64),
            fb(free as f64)
        ));
    }


    text.push_str("\nFIZIKSEL DISK SAGLIGI\n");

    let disks = crate::hardware::scan();

    if disks.is_empty() {
        text.push_str(
            "Disk saglik bilgileri okunamadi.\n"
        );
    }

    for disk in disks {
        text.push_str(&format!(
            "Disk: {}\nTur: {}\nKapasite: {}\nDurum: {}\n",
            disk.name,
            disk.media_type,
            disk.size,
            disk.health
        ));

        match crate::hardware::health_level(&disk.health) {
            crate::hardware::HealthLevel::Healthy => {
                text.push_str(
                    "Aciklama: Windows diski saglikli bildiriyor.\n"
                );
            }

            crate::hardware::HealthLevel::Warning => {
                text.push_str(
                    "UYARI: Disk durumunu kontrol edin ve onemli dosyalarinizi yedekleyin.\n"
                );
            }

            crate::hardware::HealthLevel::Critical => {
                text.push_str(
                    "KRITIK: Disk sorun bildiriyor. Onemli verilerinizi guvenli bir ortama yedekleyin.\n"
                );
            }

            crate::hardware::HealthLevel::Unknown => {
                text.push_str(
                    "Aciklama: Disk sagligi dogrulanamadi.\n"
                );
            }
        }

        text.push('\n');
    }

    let dir = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|_| std::env::current_dir())
        .map_err(|e| e.to_string())?;

    let path = dir.join("HFix-Sistem-Raporu.txt");

    std::fs::write(&path, text)
        .map_err(|e| e.to_string())?;

    Ok(path.display().to_string())
}

use std::path::PathBuf;
