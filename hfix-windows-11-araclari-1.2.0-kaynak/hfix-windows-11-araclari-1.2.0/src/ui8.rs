//! Guncelleme bolumu: Yazilim Guncelleme (winget) ve Surucu Guncelleme (Windows Update surucu
//! katalogu) sayfalari.

use crate::drvupdate::{self, Machine, Problem, Update};
use crate::lang::t;
use crate::mon::{Cmd, Snapshot};
use crate::swupdate::{self, Pkg, Status};
use crate::{card, pal, primary, tr, tweak, win, App};
use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use std::sync::{Arc, Mutex};

// ------------------------------------------------------------------ durum

#[derive(Default)]
struct SwInner {
    busy: bool,
    scanned: bool,
    /// None: henuz denetlenmedi.
    has_winget: Option<bool>,
    pkgs: Vec<Pkg>,
    status: String,
    note: Option<(bool, String)>,
    step: (usize, usize),
}

#[derive(Default)]
struct DrvInner {
    busy: bool,
    scanned: bool,
    problems: Vec<Problem>,
    updates: Vec<Update>,
    machine: Machine,
    status: String,
    note: Option<(bool, String)>,
    /// Windows Update aramasi basarisizsa nedeni.
    error: Option<String>,
}

#[derive(Default)]
pub struct State {
    sw: Arc<Mutex<SwInner>>,
    sw_asked: bool,
    sw_confirm: bool,
    drv: Arc<Mutex<DrvInner>>,
    drv_asked: bool,
    drv_confirm: bool,
    /// Kurulumdan once geri yukleme noktasi olusturulsun mu? (varsayilan: evet)
    drv_restore_point: Option<bool>,
}

fn short(s: &str, n: usize) -> String {
    let c = s.chars().count();
    if c <= n {
        s.to_string()
    } else {
        let mut o: String = s.chars().take(n.saturating_sub(1)).collect();
        o.push('…');
        o
    }
}

impl App {
    // ================================================================ yazilim

    fn sw_scan(&self, ctx: &egui::Context) {
        let (st, ctx) = (self.ui8.sw.clone(), ctx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.note = None;
            g.status = t("Güncellemeler aranıyor…", "Looking for updates…").into();
        }
        std::thread::spawn(move || {
            let result = if swupdate::available() {
                Some(swupdate::scan())
            } else {
                None
            };
            if let Ok(mut g) = st.lock() {
                match result {
                    None => {
                        g.has_winget = Some(false);
                        g.pkgs.clear();
                    }
                    Some(Ok(list)) => {
                        g.has_winget = Some(true);
                        g.pkgs = list;
                    }
                    Some(Err(_)) => {
                        g.has_winget = Some(false);
                        g.pkgs.clear();
                    }
                }
                g.busy = false;
                g.scanned = true;
                g.status.clear();
            }
            ctx.request_repaint();
        });
    }

    fn sw_install(&self, ctx: &egui::Context, chosen: Vec<Pkg>) {
        let (st, ctx, tx) = (self.ui8.sw.clone(), ctx.clone(), self.tx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.note = None;
        }
        std::thread::spawn(move || {
            let n = chosen.len();
            let (mut ok, mut failed) = (0usize, Vec::<String>::new());
            for (i, p) in chosen.iter().enumerate() {
                if let Ok(mut g) = st.lock() {
                    g.step = (i, n);
                    g.status = tr!("Güncelleniyor: {}", "Updating: {}", p.name);
                    if let Some(x) = g.pkgs.iter_mut().find(|x| x.id == p.id) {
                        x.status = Status::Working;
                    }
                }
                ctx.request_repaint();
                let res = swupdate::upgrade(p);
                if let Ok(mut g) = st.lock() {
                    if let Some(x) = g.pkgs.iter_mut().find(|x| x.id == p.id) {
                        x.status = match &res {
                            Ok(()) => Status::Done,
                            Err(e) => Status::Failed(e.clone()),
                        };
                    }
                }
                match res {
                    Ok(()) => ok += 1,
                    Err(e) => failed.push(format!("{} ({})", p.name, e)),
                }
                ctx.request_repaint();
            }
            let mut msg = tr!("{} program güncellendi.", "{} programs were updated.", ok);
            if !failed.is_empty() {
                msg += &tr!(
                    " Güncellenemeyen: {}",
                    " Could not be updated: {}",
                    failed.join("; ")
                );
            }
            let _ = tx.send(Cmd::Note(tr!("Yazılım güncelleme — {}", "Software update — {}", msg)));
            // Listeyi yenile: basariyla guncellenenler artik listede olmaz.
            let fresh = swupdate::scan().ok();
            if let Ok(mut g) = st.lock() {
                if let Some(list) = fresh {
                    g.pkgs = list;
                }
                g.busy = false;
                g.status.clear();
                g.note = Some((failed.is_empty(), msg));
            }
            ctx.request_repaint();
        });
    }

    pub(crate) fn software_tab(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let c = pal(ui);
        if !self.ui8.sw_asked {
            self.ui8.sw_asked = true;
            self.sw_scan(ui.ctx());
        }
        let (busy, scanned, has_winget, pkgs, status, note, step) = {
            let g = self.ui8.sw.lock().unwrap();
            (g.busy, g.scanned, g.has_winget, g.pkgs.clone(), g.status.clone(), g.note.clone(), g.step)
        };
        let selected: Vec<Pkg> = pkgs.iter().filter(|p| p.on).cloned().collect();
        let mut flips: Vec<(usize, bool)> = Vec::new();
        let mut set_all: Option<bool> = None;
        let (mut do_scan, mut do_install) = (false, false);

        if !s.admin {
            ui.colored_label(
                c.orange,
                t(
                    "Sınırlı mod: bazı programların güncellenmesi için programı yönetici olarak açın.",
                    "Limited mode: open the program as administrator to update some programs.",
                ),
            );
        }

        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t("Yazılım güncelleme", "Software update")).size(16.0).strong());
            ui.add(
                egui::Label::new(
                    RichText::new(t(
                        "Yüklü programların yeni sürümleri Windows'un resmi paket yöneticisi winget ile bulunur. winget, her programı yayıncısının kendi indirme adresinden indirir ve dosya özetini (SHA-256) doğrular; özet tutmazsa kurmaz. Yalnızca winget deposunda bulunan programlar listelenir. Açık olan programların güncellenebilmesi için önce kapatılması gerekebilir.",
                        "New versions of installed programs are found with winget, the official Windows package manager. winget downloads each program from its publisher's own download address and verifies the file hash (SHA-256); it does not install on a mismatch. Only programs that are in the winget catalog are listed. Programs that are running may need to be closed before they can be updated.",
                    ))
                    .weak(),
                )
                .wrap(),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let can = !busy && !selected.is_empty();
                if ui
                    .add_enabled(
                        can,
                        primary(&tr!(
                            "    Seçilenleri güncelle ({})    ",
                            "    Update selected ({})    ",
                            selected.len()
                        ))
                        .min_size(egui::vec2(230.0, 36.0)),
                    )
                    .clicked()
                {
                    self.ui8.sw_confirm = true;
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(t("Güncellemeleri ara", "Check for updates")).min_size(egui::vec2(0.0, 36.0)),
                    )
                    .clicked()
                {
                    do_scan = true;
                }
            });
            if self.ui8.sw_confirm && !busy {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        c.orange,
                        tr!(
                            "{} program sessizce güncellenecek. Devam edilsin mi?",
                            "{} programs will be updated silently. Continue?",
                            selected.len()
                        ),
                    );
                    if ui.button(t("Evet, güncelle", "Yes, update")).clicked() {
                        do_install = true;
                        self.ui8.sw_confirm = false;
                    }
                    if ui.button(t("Vazgeç", "Cancel")).clicked() {
                        self.ui8.sw_confirm = false;
                    }
                });
            }
            if busy {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(&status);
                });
                if step.1 > 0 {
                    ui.add(
                        egui::ProgressBar::new(step.0 as f32 / step.1.max(1) as f32)
                            .desired_width(330.0)
                            .desired_height(8.0),
                    );
                }
            } else if let Some((ok, text)) = &note {
                ui.add_space(4.0);
                ui.colored_label(if *ok { c.green } else { c.orange }, text);
            }
        });
        ui.add_space(6.0);

        if scanned && !busy {
            if has_winget == Some(false) {
                card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.colored_label(
                        c.orange,
                        t(
                            "winget bulunamadı. Windows 11'de ve güncel Windows 10'da \"Uygulama Yükleyici\" (App Installer) ile birlikte gelir.",
                            "winget was not found. On Windows 11 and up-to-date Windows 10 it comes with \"App Installer\".",
                        ),
                    );
                    if ui.button(t("Uygulama Yükleyici'yi Microsoft Store'da aç", "Open App Installer in the Microsoft Store")).clicked() {
                        win::shell_open("ms-windows-store://pdp/?productid=9NBLGGH4NNS1", "");
                    }
                });
            } else if pkgs.is_empty() {
                ui.colored_label(
                    c.green,
                    t(
                        "✔ winget deposundaki tüm programlarınız güncel.",
                        "✔ All your programs in the winget catalog are up to date.",
                    ),
                );
            }
        }

        if !pkgs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr!("{} güncelleme bulundu", "{} updates found", pkgs.len())).strong());
                ui.separator();
                if ui.small_button(t("Tümünü seç", "Select all")).clicked() {
                    set_all = Some(true);
                }
                if ui.small_button(t("Hiçbirini seçme", "Select none")).clicked() {
                    set_all = Some(false);
                }
            });
            ui.add_space(4.0);
            TableBuilder::new(ui)
                .striped(true)
                .resizable(false)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(30.0))
                .column(Column::initial(250.0).at_least(120.0).clip(true))
                .column(Column::initial(200.0).at_least(100.0).clip(true))
                .column(Column::exact(110.0))
                .column(Column::exact(110.0))
                .column(Column::remainder().at_least(100.0).clip(true))
                .header(24.0, |mut h| {
                    for head in [
                        "",
                        t("Program", "Program"),
                        t("Kimlik", "Id"),
                        t("Sürüm", "Version"),
                        t("Yeni sürüm", "New version"),
                        t("Durum", "Status"),
                    ] {
                        h.col(|ui| {
                            ui.label(RichText::new(head).strong());
                        });
                    }
                })
                .body(|body| {
                    body.rows(22.0, pkgs.len(), |mut row| {
                        let i = row.index();
                        let p = &pkgs[i];
                        row.col(|ui| {
                            let mut on = p.on;
                            if ui.add_enabled(!busy, egui::Checkbox::new(&mut on, "")).changed() {
                                flips.push((i, on));
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&p.name).strong()).on_hover_text(&p.name);
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&p.id).weak()).on_hover_text(&p.source);
                        });
                        row.col(|ui| {
                            ui.label(&p.version);
                        });
                        row.col(|ui| {
                            ui.colored_label(c.green, &p.available);
                        });
                        row.col(|ui| match &p.status {
                            Status::Idle => {}
                            Status::Working => {
                                ui.spinner();
                            }
                            Status::Done => {
                                ui.colored_label(c.green, t("✔ güncellendi", "✔ updated"));
                            }
                            Status::Failed(e) => {
                                ui.colored_label(c.red, t("✖ başarısız", "✖ failed")).on_hover_text(e);
                            }
                        });
                    });
                });
        }

        if set_all.is_some() || !flips.is_empty() {
            if let Ok(mut g) = self.ui8.sw.lock() {
                if let Some(v) = set_all {
                    g.pkgs.iter_mut().for_each(|p| p.on = v);
                }
                for (i, v) in flips {
                    if let Some(x) = g.pkgs.get_mut(i) {
                        x.on = v;
                    }
                }
            }
        }
        if do_scan {
            self.sw_scan(ui.ctx());
        }
        if do_install {
            self.sw_install(ui.ctx(), selected);
        }
    }

    // ================================================================ surucu

    fn drv_scan(&self, ctx: &egui::Context) {
        let (st, ctx) = (self.ui8.drv.clone(), ctx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.note = None;
            g.status = t(
                "Sürücüler taranıyor… (Windows Update sorgulanıyor, birkaç dakika sürebilir)",
                "Scanning drivers… (querying Windows Update, this can take a few minutes)",
            )
            .into();
        }
        std::thread::spawn(move || {
            let problems = drvupdate::problems();
            let machine = drvupdate::machine();
            let found = drvupdate::search();
            if let Ok(mut g) = st.lock() {
                g.problems = problems;
                g.machine = machine;
                match found {
                    Ok(list) => {
                        g.updates = list;
                        g.error = None;
                    }
                    Err(e) => {
                        g.updates.clear();
                        g.error = Some(e);
                    }
                }
                g.busy = false;
                g.scanned = true;
                g.status.clear();
            }
            ctx.request_repaint();
        });
    }

    fn drv_install(&self, ctx: &egui::Context, ids: Vec<String>, restore_point: bool) {
        let (st, ctx, tx) = (self.ui8.drv.clone(), ctx.clone(), self.tx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.note = None;
            g.status = t(
                "Sürücüler indiriliyor ve kuruluyor… Bu işlem sırasında ekran kısa süre titreyebilir.",
                "Downloading and installing drivers… The screen may flicker briefly during this.",
            )
            .into();
        }
        std::thread::spawn(move || {
            let mut rp_failed = false;
            if restore_point {
                if let Ok(mut g) = st.lock() {
                    g.status = t("Geri yükleme noktası oluşturuluyor…", "Creating a restore point…").into();
                }
                ctx.request_repaint();
                rp_failed = !tweak::restore_point();
                if let Ok(mut g) = st.lock() {
                    g.status = t(
                        "Sürücüler indiriliyor ve kuruluyor… Bu işlem sırasında ekran kısa süre titreyebilir.",
                        "Downloading and installing drivers… The screen may flicker briefly during this.",
                    )
                    .into();
                }
            }
            ctx.request_repaint();
            let (ok_flag, mut msg) = match drvupdate::install(&ids) {
                Ok(rep) => {
                    let mut m = tr!("{} sürücü kuruldu.", "{} drivers were installed.", rep.ok);
                    if !rep.failed.is_empty() {
                        m += &tr!(" Kurulamayan: {}", " Not installed: {}", rep.failed.join("; "));
                    }
                    if rep.reboot {
                        m += t(" Değişikliklerin tamamlanması için bilgisayarı yeniden başlatın.", " Restart the computer to finish the changes.");
                    }
                    (rep.failed.is_empty(), m)
                }
                Err(e) => (
                    false,
                    tr!("Sürücüler kurulamadı: {}", "Drivers could not be installed: {}", e),
                ),
            };
            if rp_failed {
                msg += t(
                    " (Geri yükleme noktası oluşturulamadı; Sistem Koruması kapalı olabilir.)",
                    " (A restore point could not be created; System Protection may be off.)",
                );
            }
            let _ = tx.send(Cmd::Note(tr!("Sürücü güncelleme — {}", "Driver update — {}", msg)));
            let problems = drvupdate::problems();
            let found = drvupdate::search();
            if let Ok(mut g) = st.lock() {
                g.problems = problems;
                if let Ok(list) = found {
                    g.updates = list;
                    g.error = None;
                }
                g.busy = false;
                g.status.clear();
                g.note = Some((ok_flag, msg));
            }
            ctx.request_repaint();
        });
    }

    pub(crate) fn driver_tab(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let c = pal(ui);
        if !self.ui8.drv_asked {
            self.ui8.drv_asked = true;
            self.drv_scan(ui.ctx());
        }
        let (busy, scanned, problems, updates, machine, status, note, error) = {
            let g = self.ui8.drv.lock().unwrap();
            (
                g.busy,
                g.scanned,
                g.problems.clone(),
                g.updates.clone(),
                g.machine.clone(),
                g.status.clone(),
                g.note.clone(),
                g.error.clone(),
            )
        };
        let selected: Vec<String> = updates.iter().filter(|u| u.on).map(|u| u.id.clone()).collect();
        let mut restore_point = self.ui8.drv_restore_point.unwrap_or(true);
        let mut flips: Vec<(usize, bool)> = Vec::new();
        let mut set_all: Option<bool> = None;
        let (mut do_scan, mut do_install) = (false, false);

        if !s.admin {
            ui.colored_label(
                c.orange,
                t(
                    "Sınırlı mod: sürücü kurmak için programı yönetici olarak açın.",
                    "Limited mode: open the program as administrator to install drivers.",
                ),
            );
        }

        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t("Sürücü güncelleme", "Driver update")).size(16.0).strong());
            ui.add(
                egui::Label::new(
                    RichText::new(t(
                        "Eksik ve yeni sürücüler Windows Update'in sürücü kataloğundan bulunur. Katalogdaki sürücüleri donanım üreticileri hazırlar ve Microsoft imzalar; indirme ve kurulum Windows'un kendi aracıyla yapılır. Katalogda bulunmayan sürücüler (ör. bazı ekran kartı ve dizüstü bilgisayar yazılımları) için aşağıdaki üretici sayfaları açılır; oradan indirdiğiniz dosyaları kendiniz çalıştırırsınız.",
                        "Missing and newer drivers are found in the Windows Update driver catalog. Hardware makers prepare the drivers in the catalog and Microsoft signs them; they are downloaded and installed by Windows' own tool. For drivers that are not in the catalog (for example some graphics card and laptop software) the maker pages below are opened; you run the files you download there yourself.",
                    ))
                    .weak(),
                )
                .wrap(),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let can = !busy && s.admin && !selected.is_empty();
                if ui
                    .add_enabled(
                        can,
                        primary(&tr!(
                            "    Seçilen sürücüleri kur ({})    ",
                            "    Install selected drivers ({})    ",
                            selected.len()
                        ))
                        .min_size(egui::vec2(260.0, 36.0)),
                    )
                    .clicked()
                {
                    self.ui8.drv_confirm = true;
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(t("Sürücüleri tara", "Scan drivers")).min_size(egui::vec2(0.0, 36.0)),
                    )
                    .clicked()
                {
                    do_scan = true;
                }
                if ui
                    .button(t("Aygıt Yöneticisi", "Device Manager"))
                    .clicked()
                {
                    win::shell_open("devmgmt.msc", "");
                }
            });
            ui.checkbox(
                &mut restore_point,
                t(
                    "Kurmadan önce sistem geri yükleme noktası oluştur (önerilir)",
                    "Create a system restore point before installing (recommended)",
                ),
            );
            if self.ui8.drv_confirm && !busy {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        c.orange,
                        tr!(
                            "{} sürücü indirilip kurulacak. Devam edilsin mi?",
                            "{} drivers will be downloaded and installed. Continue?",
                            selected.len()
                        ),
                    );
                    if ui.button(t("Evet, kur", "Yes, install")).clicked() {
                        do_install = true;
                        self.ui8.drv_confirm = false;
                    }
                    if ui.button(t("Vazgeç", "Cancel")).clicked() {
                        self.ui8.drv_confirm = false;
                    }
                });
            }
            if busy {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label(&status);
                });
            } else if let Some((ok, text)) = &note {
                ui.add_space(4.0);
                ui.colored_label(if *ok { c.green } else { c.orange }, text);
            }
        });
        self.ui8.drv_restore_point = Some(restore_point);
        ui.add_space(6.0);

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let full = ui.available_width() - 28.0;

            // ---- sorunlu aygitlar
            if scanned && !problems.is_empty() {
                card(ui).show(ui, |ui| {
                    ui.set_width(full);
                    ui.label(
                        RichText::new(tr!(
                            "Sorun bildiren aygıtlar ({})",
                            "Devices reporting a problem ({})",
                            problems.len()
                        ))
                        .strong()
                        .color(c.red),
                    );
                    ui.label(
                        RichText::new(t(
                            "Windows bu aygıtlar için sürücü bulamadı ya da sürücü çalışmıyor. Aşağıdaki listede karşılığı varsa kurun; yoksa üretici sayfasından sürücüyü indirin.",
                            "Windows found no driver for these devices, or the driver does not work. Install the match in the list below if there is one; otherwise download the driver from the maker's page.",
                        ))
                        .weak(),
                    );
                    ui.add_space(4.0);
                    for p in &problems {
                        ui.horizontal_wrapped(|ui| {
                            let name = if p.name.is_empty() { t("Bilinmeyen aygıt", "Unknown device") } else { p.name.as_str() };
                            ui.label(RichText::new(name).strong());
                            if !p.class.is_empty() {
                                ui.label(RichText::new(&p.class).weak());
                            }
                            ui.colored_label(c.orange, p.reason());
                        });
                    }
                });
                ui.add_space(6.0);
            }

            // ---- bulunan surucu guncellemeleri
            if scanned {
                if let Some(e) = &error {
                    ui.colored_label(
                        c.orange,
                        tr!(
                            "Windows Update sürücü kataloğu sorgulanamadı: {}",
                            "The Windows Update driver catalog could not be queried: {}",
                            e
                        ),
                    );
                } else if updates.is_empty() && !busy {
                    ui.colored_label(
                        c.green,
                        t(
                            "✔ Windows Update kataloğunda kurulmamış sürücü bulunamadı.",
                            "✔ No uninstalled drivers were found in the Windows Update catalog.",
                        ),
                    );
                }
            }
            if !updates.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tr!("{} sürücü bulundu", "{} drivers found", updates.len())).strong());
                    ui.separator();
                    if ui.small_button(t("Tümünü seç", "Select all")).clicked() {
                        set_all = Some(true);
                    }
                    if ui.small_button(t("Hiçbirini seçme", "Select none")).clicked() {
                        set_all = Some(false);
                    }
                });
                ui.add_space(4.0);
                ui.push_id("drv_table", |ui| {
                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(false)
                        .vscroll(false)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::exact(30.0))
                        .column(Column::initial(380.0).at_least(160.0).clip(true))
                        .column(Column::initial(160.0).at_least(80.0).clip(true))
                        .column(Column::exact(110.0))
                        .column(Column::exact(80.0))
                        .column(Column::remainder().at_least(60.0).clip(true))
                        .header(24.0, |mut h| {
                            for head in [
                                "",
                                t("Sürücü", "Driver"),
                                t("Üretici", "Maker"),
                                t("Tür", "Class"),
                                t("Tarih", "Date"),
                                t("Boyut", "Size"),
                            ] {
                                h.col(|ui| {
                                    ui.label(RichText::new(head).strong());
                                });
                            }
                        })
                        .body(|mut body| {
                            for (i, u) in updates.iter().enumerate() {
                                body.row(22.0, |mut row| {
                                    row.col(|ui| {
                                        let mut on = u.on;
                                        if ui.add_enabled(!busy, egui::Checkbox::new(&mut on, "")).changed() {
                                            flips.push((i, on));
                                        }
                                    });
                                    row.col(|ui| {
                                        ui.label(RichText::new(&u.title).strong()).on_hover_text(&u.title);
                                    });
                                    row.col(|ui| {
                                        ui.label(&u.maker);
                                    });
                                    row.col(|ui| {
                                        ui.label(RichText::new(&u.class).weak());
                                    });
                                    row.col(|ui| {
                                        ui.label(&u.date);
                                    });
                                    row.col(|ui| {
                                        if !u.mb.is_empty() {
                                            ui.label(format!("{} MB", u.mb));
                                        }
                                    });
                                });
                            }
                        });
                });
                ui.add_space(6.0);
            }

            // ---- uretici sayfalari
            card(ui).show(ui, |ui| {
                ui.set_width(full);
                ui.label(RichText::new(t("Üretici sayfaları", "Maker pages")).strong());
                ui.label(
                    RichText::new(t(
                        "Ekran kartı, yonga seti ve dizüstü bilgisayar sürücülerinin en güncel sürümleri çoğu zaman üreticinin kendi sayfasında olur. Yalnızca üreticinin resmi sayfasından indirin.",
                        "The newest graphics card, chipset and laptop drivers are often on the maker's own page. Download only from the maker's official page.",
                    ))
                    .weak(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(url) = drvupdate::maker_page(&machine) {
                        let label = if machine.maker.is_empty() {
                            t("Bilgisayar üreticisi", "Computer maker").to_string()
                        } else {
                            tr!("{} destek sayfası", "{} support page", short(&machine.maker, 28))
                        };
                        if ui
                            .button(label)
                            .on_hover_text(if machine.model.is_empty() { url.clone() } else { format!("{} — {}", machine.model, url) })
                            .clicked()
                        {
                            win::shell_open(&url, "");
                        }
                    }
                    for (name, url) in [
                        ("NVIDIA", "https://www.nvidia.com/Download/index.aspx"),
                        ("AMD", "https://www.amd.com/en/support"),
                        ("Intel", "https://www.intel.com/content/www/us/en/download-center/home.html"),
                    ] {
                        if ui.button(name).on_hover_text(url).clicked() {
                            win::shell_open(url, "");
                        }
                    }
                });
            });
        });

        if set_all.is_some() || !flips.is_empty() {
            if let Ok(mut g) = self.ui8.drv.lock() {
                if let Some(v) = set_all {
                    g.updates.iter_mut().for_each(|u| u.on = v);
                }
                for (i, v) in flips {
                    if let Some(x) = g.updates.get_mut(i) {
                        x.on = v;
                    }
                }
            }
        }
        if do_scan {
            self.drv_scan(ui.ctx());
        }
        if do_install {
            self.drv_install(ui.ctx(), selected, restore_point);
        }
    }
}
