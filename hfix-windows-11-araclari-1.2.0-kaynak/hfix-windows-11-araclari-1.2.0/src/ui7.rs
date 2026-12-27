//! Kayit Defteri sayfasi: yetim kayitlari bulur; kullanici isaretlediklerini yedekleyip siler.

use crate::lang::t;
use crate::mon::{Cmd, Snapshot};
use crate::regclean::{self, Issue, Kind};
use crate::{card, pal, primary, tr, win, App};
use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Inner {
    busy: bool,
    scanned: bool,
    issues: Vec<Issue>,
    status: String,
    /// Son islemin sonucu: (basarili mi, metin).
    note: Option<(bool, String)>,
    /// Geri yuklenebilecek son yedek klasoru.
    backup: Option<PathBuf>,
}

#[derive(Default)]
pub struct State {
    st: Arc<Mutex<Inner>>,
    asked: bool,
    /// Silme onayi bekleniyor mu?
    confirm: bool,
    confirm_restore: bool,
}

impl App {
    fn reg_scan(&self, ctx: &egui::Context) {
        let (st, ctx) = (self.ui7.st.clone(), ctx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.status = t("Kayıt defteri taranıyor…", "Scanning the registry…").into();
        }
        std::thread::spawn(move || {
            let found = regclean::scan();
            let backup = regclean::latest_backup();
            if let Ok(mut g) = st.lock() {
                g.issues = found;
                g.backup = backup;
                g.busy = false;
                g.scanned = true;
                g.status.clear();
            }
            ctx.request_repaint();
        });
    }

    fn reg_apply(&self, ctx: &egui::Context, chosen: Vec<Issue>) {
        let (st, ctx, tx) = (self.ui7.st.clone(), ctx.clone(), self.tx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.note = None;
            g.status = t("Yedekleniyor ve temizleniyor…", "Backing up and cleaning…").into();
        }
        std::thread::spawn(move || {
            let out = regclean::apply(&chosen);
            let found = regclean::scan();
            let backup = regclean::latest_backup();
            let msg = if out.failed == 0 {
                tr!(
                    "{} kayıt yedeklendi ve silindi.",
                    "{} entries were backed up and deleted.",
                    out.removed
                )
            } else {
                tr!(
                    "{} kayıt silindi, {} kayıt silinemedi (yönetici izni gerekebilir).",
                    "{} entries deleted, {} could not be deleted (administrator rights may be needed).",
                    out.removed,
                    out.failed
                )
            };
            let _ = tx.send(Cmd::Note(tr!("Kayıt defteri — {}", "Registry — {}", msg)));
            if let Ok(mut g) = st.lock() {
                g.issues = found;
                g.backup = backup;
                g.busy = false;
                g.scanned = true;
                g.status.clear();
                g.note = Some((out.failed == 0, msg));
            }
            ctx.request_repaint();
        });
    }

    fn reg_restore(&self, ctx: &egui::Context, dir: PathBuf) {
        let (st, ctx, tx) = (self.ui7.st.clone(), ctx.clone(), self.tx.clone());
        if let Ok(mut g) = st.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
            g.note = None;
            g.status = t("Yedek geri yükleniyor…", "Restoring the backup…").into();
        }
        std::thread::spawn(move || {
            let (ok, total) = regclean::restore(&dir);
            let found = regclean::scan();
            let backup = regclean::latest_backup();
            let msg = tr!(
                "Yedekten {} / {} dosya geri yüklendi.",
                "{} of {} backup files were restored.",
                ok,
                total
            );
            let _ = tx.send(Cmd::Note(tr!("Kayıt defteri — {}", "Registry — {}", msg)));
            if let Ok(mut g) = st.lock() {
                g.issues = found;
                g.backup = backup;
                g.busy = false;
                g.scanned = true;
                g.status.clear();
                g.note = Some((ok == total && total > 0, msg));
            }
            ctx.request_repaint();
        });
    }

    pub(crate) fn registry_tab(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let c = pal(ui);
        if !self.ui7.asked {
            self.ui7.asked = true;
            self.reg_scan(ui.ctx());
        }
        let (busy, scanned, issues, status, note, backup) = {
            let g = self.ui7.st.lock().unwrap();
            (g.busy, g.scanned, g.issues.clone(), g.status.clone(), g.note.clone(), g.backup.clone())
        };
        let selected: Vec<Issue> = issues.iter().filter(|i| i.on).cloned().collect();
        let mut flips: Vec<(usize, bool)> = Vec::new();
        let mut kind_sets: Vec<(Kind, bool)> = Vec::new();
        let mut set_all: Option<bool> = None;
        let mut do_scan = false;
        let mut do_apply = false;
        let mut do_restore = false;

        if !s.admin {
            ui.colored_label(
                c.orange,
                t(
                    "Sınırlı mod: sistem geneli (HKLM) kayıtları silmek için programı yönetici olarak açın.",
                    "Limited mode: open the program as administrator to delete system-wide (HKLM) entries.",
                ),
            );
        }

        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t("Kayıt defteri hatalarını bul ve temizle", "Find and clean registry errors")).size(16.0).strong());
            ui.add(
                egui::Label::new(
                    RichText::new(t(
                        "Yalnızca gösterdiği dosya artık diskte olmayan kayıtlar listelenir; bunların silinmesi Windows'a ve programlarınıza zarar vermez. Dosya ilişkilendirmeleri, sürücü, servis ve Microsoft kayıtları taranmaz. Silinen her kayıt önce yedeklenir ve aşağıdan geri yüklenebilir.",
                        "Only entries whose file no longer exists on the disk are listed; deleting them does not harm Windows or your programs. File associations, drivers, services and Microsoft entries are not scanned. Every deleted entry is backed up first and can be restored below.",
                    ))
                    .weak(),
                )
                .wrap(),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let can = !busy && scanned && !selected.is_empty();
                if ui
                    .add_enabled(
                        can,
                        primary(&tr!(
                            "    Seçilenleri yedekle ve sil ({})    ",
                            "    Back up and delete selected ({})    ",
                            selected.len()
                        ))
                        .min_size(egui::vec2(260.0, 36.0)),
                    )
                    .clicked()
                {
                    self.ui7.confirm = true;
                    self.ui7.confirm_restore = false;
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(t("Yeniden tara", "Scan again")).min_size(egui::vec2(0.0, 36.0)),
                    )
                    .clicked()
                {
                    do_scan = true;
                }
                if ui
                    .add_enabled(
                        !busy && backup.is_some(),
                        egui::Button::new(t("Son yedeği geri yükle", "Restore the last backup")).min_size(egui::vec2(0.0, 36.0)),
                    )
                    .on_hover_text(t(
                        "En son silme işleminde alınan yedeği kayıt defterine geri koyar.",
                        "Puts the backup made by the last deletion back into the registry.",
                    ))
                    .clicked()
                {
                    self.ui7.confirm_restore = true;
                    self.ui7.confirm = false;
                }
                if ui
                    .add_enabled(
                        regclean::backup_dir().map_or(false, |d| d.exists()),
                        egui::Button::new(t("Yedek klasörünü aç", "Open the backup folder")).min_size(egui::vec2(0.0, 36.0)),
                    )
                    .clicked()
                {
                    if let Some(d) = regclean::backup_dir() {
                        win::shell_open("explorer.exe", &format!("\"{}\"", d.display()));
                    }
                }
            });

            if self.ui7.confirm && !busy {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        c.orange,
                        tr!(
                            "{} kayıt yedeklenip silinecek. Devam edilsin mi?",
                            "{} entries will be backed up and deleted. Continue?",
                            selected.len()
                        ),
                    );
                    if ui.button(t("Evet, sil", "Yes, delete")).clicked() {
                        do_apply = true;
                        self.ui7.confirm = false;
                    }
                    if ui.button(t("Vazgeç", "Cancel")).clicked() {
                        self.ui7.confirm = false;
                    }
                });
            }
            if self.ui7.confirm_restore && !busy {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        c.orange,
                        t(
                            "Son yedekteki kayıtlar kayıt defterine geri yazılacak. Devam edilsin mi?",
                            "The entries in the last backup will be written back to the registry. Continue?",
                        ),
                    );
                    if ui.button(t("Evet, geri yükle", "Yes, restore")).clicked() {
                        do_restore = true;
                        self.ui7.confirm_restore = false;
                    }
                    if ui.button(t("Vazgeç", "Cancel")).clicked() {
                        self.ui7.confirm_restore = false;
                    }
                });
            }

            if busy {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(&status);
                });
            } else if let Some((ok, text)) = &note {
                ui.add_space(4.0);
                ui.colored_label(if *ok { c.green } else { c.orange }, text);
            }
        });
        ui.add_space(6.0);

        // ---- kategori ozeti ve toplu secim
        if scanned {
            if issues.is_empty() {
                ui.colored_label(
                    c.green,
                    t(
                        "✔ Kayıt defterinde silinmesi gereken yetim kayıt bulunamadı.",
                        "✔ No orphaned registry entries were found.",
                    ),
                );
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr!("{} sorun bulundu", "{} problems found", issues.len())).strong(),
                    );
                    ui.separator();
                    if ui.small_button(t("Tümünü seç", "Select all")).clicked() {
                        set_all = Some(true);
                    }
                    if ui.small_button(t("Hiçbirini seçme", "Select none")).clicked() {
                        set_all = Some(false);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for k in Kind::ALL {
                        let n = issues.iter().filter(|i| i.kind == k).count();
                        if n == 0 {
                            continue;
                        }
                        let mut all_on = issues.iter().filter(|i| i.kind == k).all(|i| i.on);
                        if ui
                            .checkbox(&mut all_on, format!("{} ({})", k.title(), n))
                            .on_hover_text(k.desc())
                            .changed()
                        {
                            kind_sets.push((k, all_on));
                        }
                    }
                });
                ui.add_space(4.0);

                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(false)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::exact(30.0))
                    .column(Column::exact(150.0))
                    .column(Column::initial(240.0).at_least(120.0).clip(true))
                    .column(Column::remainder().at_least(160.0).clip(true))
                    .header(24.0, |mut h| {
                        for head in [
                            "",
                            t("Tür", "Type"),
                            t("Kayıt", "Entry"),
                            t("Bulunamayan dosya", "File that is missing"),
                        ] {
                            h.col(|ui| {
                                ui.label(RichText::new(head).strong());
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(22.0, issues.len(), |mut row| {
                            let i = row.index();
                            let it = &issues[i];
                            row.col(|ui| {
                                let mut on = it.on;
                                if ui.add_enabled(!busy, egui::Checkbox::new(&mut on, "")).changed() {
                                    flips.push((i, on));
                                }
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(it.kind.short()).weak());
                            });
                            row.col(|ui| {
                                ui.label(&it.name).on_hover_text(it.full_path());
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&it.missing).weak()).on_hover_text(&it.missing);
                            });
                        });
                    });
            }
        }

        // ---- degisiklikleri uygula (cizimden sonra)
        if !flips.is_empty() || !kind_sets.is_empty() || set_all.is_some() {
            if let Ok(mut g) = self.ui7.st.lock() {
                if let Some(v) = set_all {
                    g.issues.iter_mut().for_each(|i| i.on = v);
                }
                for (k, v) in kind_sets {
                    g.issues.iter_mut().filter(|i| i.kind == k).for_each(|i| i.on = v);
                }
                for (i, v) in flips {
                    if let Some(x) = g.issues.get_mut(i) {
                        x.on = v;
                    }
                }
            }
        }
        if do_scan {
            self.reg_scan(ui.ctx());
        }
        if do_apply {
            self.reg_apply(ui.ctx(), selected);
        }
        if do_restore {
            if let Some(d) = backup {
                self.reg_restore(ui.ctx(), d);
            }
        }
    }
}
