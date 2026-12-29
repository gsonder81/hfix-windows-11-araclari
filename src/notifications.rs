use eframe::egui::{self, Color32, RichText};

use crate::{lang, Snapshot};

pub struct Notice {
    pub title: &'static str,
    pub detail: &'static str,
    pub color: Color32,
    pub target: Option<crate::Tab>,
}

pub fn collect(s: &Snapshot, ui: &egui::Ui) -> Vec<Notice> {
    let colors = crate::pal(ui);
    let mut notices = Vec::new();


    let scan_id = egui::Id::new("hfix_hardware_scan");

    let shared = ui.ctx().data(|data| {
        data.get_temp::<crate::hardware::SharedScan>(scan_id)
    });

    if let Some(shared) = shared {
        if let Ok(state) = shared.lock() {
            let has_critical = state.disks.iter().any(|disk| {
                crate::hardware::health_level(&disk.health)
                    == crate::hardware::HealthLevel::Critical
            });

            let has_warning = state.disks.iter().any(|disk| {
                crate::hardware::health_level(&disk.health)
                    == crate::hardware::HealthLevel::Warning
            });

            if has_critical || has_warning {
                notices.push(Notice {
                    title: lang::t(
                        "Disk sağlık uyarısı",
                        "Disk health warning"
                    ),
                    detail: lang::t(
                        "Donanım Tanılama bölümündeki disk durumlarını inceleyin.",
                        "Review disk status in Hardware Diagnostics."
                    ),
                    target: Some(crate::Tab::Dashboard),
                    color: if has_critical {
                        colors.red
                    } else {
                        colors.orange
                    },
                });
            }
        }
    }

    if s.suspicious > 0 {
        notices.push(Notice {
            title: lang::t(
                "Şüpheli süreçler",
                "Suspicious processes"
            ),
            detail: lang::t(
                "Risk Analizi bölümünden inceleyin.",
                "Review them in Risk Analysis."
            ),
            target: Some(crate::Tab::Risk),
            color: colors.red,
        });
    }

    if s.cpu >= 85.0 {
        notices.push(Notice {
            title: lang::t(
                "Yüksek işlemci kullanımı",
                "High CPU usage"
            ),
            detail: lang::t(
                "Süreçler bölümünü kontrol edin.",
                "Check the Processes page."
            ),
            target: Some(crate::Tab::Procs),
            color: colors.orange,
        });
    }

    if s.mem_total > 0 {
        let ratio = s.mem_used as f32 / s.mem_total as f32;

        if ratio >= 0.90 {
            notices.push(Notice {
                title: lang::t(
                    "Yüksek bellek kullanımı",
                    "High memory usage"
                ),
                detail: lang::t(
                    "Bellek bölümünü kontrol edin.",
                    "Check the Memory page."
                ),
                target: Some(crate::Tab::Mem),
            color: colors.orange,
            });
        }
    }

    if s.unsigned > 0 {
        notices.push(Notice {
            title: lang::t(
                "İmzasız süreçler",
                "Unsigned processes"
            ),
            detail: lang::t(
                "İmzasız olmak tek başına zararlı olduğu anlamına gelmez.",
                "Unsigned does not necessarily mean malicious."
            ),
            target: Some(crate::Tab::Risk),
            color: colors.orange,
        });
    }

    if !s.admin {
        notices.push(Notice {
            title: lang::t(
                "Sınırlı yetki",
                "Limited privileges"
            ),
            detail: lang::t(
                "Bazı işlemler yönetici yetkisi gerektirebilir.",
                "Some operations may require administrator privileges."
            ),
            target: Some(crate::Tab::Settings),
            color: colors.blue,
        });
    }

    notices
}

pub fn show(ui: &mut egui::Ui, s: &Snapshot, next_tab: &mut crate::Tab) {
    let notices = collect(s, ui);

    crate::card(ui).show(ui, |ui| {
        if notices.is_empty() {
            ui.colored_label(
                crate::pal(ui).green,
                lang::t(
                    "Mevcut ölçümlerde bildirim bulunmuyor.",
                    "No notifications based on current measurements."
                )
            );
        } else {
            for notice in notices {
                ui.label(
                    RichText::new(notice.title)
                        .strong()
                        .color(notice.color)
                );

                ui.label(
                    RichText::new(notice.detail)
                        .small()
                        .weak()
                );

                if let Some(target) = notice.target {
                    if ui.button(
                        lang::t("İncele", "Review")
                    ).clicked() {
                        *next_tab = target;
                    }
                }

                ui.add_space(8.0);
            }
        }
    });
}
