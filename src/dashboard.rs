use eframe::egui::{self, RichText};

use crate::{
    fb, lang, pal, rate, Snapshot, Tab,
};

pub fn show(
    ui: &mut egui::Ui,
    s: &Snapshot,
    next_tab: &mut Tab,
) {
    let colors = pal(ui);

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading(
            lang::t("HFix Kontrol Merkezi", "HFix Control Center")
        );

        ui.label(lang::t(
            "Bilgisayarınızın genel durumunu görüntüleyin.",
            "View your computer's overall status.",
        ));

        ui.add_space(15.0);

        ui.heading(lang::t("Sistem Durumu", "System Status"));

        ui.add_space(8.0);

        ui.columns(2, |cols| {
            cols[0].group(|ui| {
                ui.label(RichText::new("CPU").strong().size(18.0));

                ui.heading(format!("{:.1}%", s.cpu));

                ui.add(
                    egui::ProgressBar::new(
                        (s.cpu / 100.0).clamp(0.0, 1.0)
                    )
                    .show_percentage()
                );
            });

            cols[1].group(|ui| {
                ui.label(
                    RichText::new(
                        lang::t("Bellek", "Memory")
                    )
                    .strong()
                    .size(18.0)
                );

                let used = s.mem_used as f32;
                let total = s.mem_total.max(1) as f32;

                let ratio = (used / total).clamp(0.0, 1.0);

                ui.heading(format!("{:.1}%", ratio * 100.0));

                ui.add(
                    egui::ProgressBar::new(ratio)
                        .show_percentage()
                );

                ui.label(format!(
                    "{} / {}",
                    fb(s.mem_used as f64),
                    fb(s.mem_total as f64)
                ));
            });
        });

        ui.add_space(12.0);

        ui.columns(2, |cols| {
            cols[0].group(|ui| {
                ui.heading(lang::t("Ağ", "Network"));

                ui.label(format!(
                    "{}: {}",
                    lang::t("İndirme", "Download"),
                    rate(s.net_down)
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("Yükleme", "Upload"),
                    rate(s.net_up)
                ));
            });

            cols[1].group(|ui| {
                ui.heading(
                    lang::t("Güvenlik", "Security")
                );

                if s.suspicious > 0 {
                    ui.colored_label(
                        colors.red,
                        format!(
                            "{} {}",
                            s.suspicious,
                            lang::t(
                                "şüpheli süreç",
                                "suspicious processes"
                            )
                        ),
                    );
                } else {
                    ui.colored_label(
                        colors.green,
                        lang::t(
                            "Şüpheli süreç bildirilmedi",
                            "No suspicious processes reported"
                        ),
                    );
                }

                if s.unsigned > 0 {
                    ui.colored_label(
                        colors.orange,
                        format!(
                            "{} {}",
                            s.unsigned,
                            lang::t(
                                "imzasız süreç",
                                "unsigned processes"
                            )
                        ),
                    );
                }
            });
        });

        ui.add_space(20.0);

        ui.heading(
            lang::t("Hızlı İşlemler", "Quick Actions")
        );

        ui.add_space(10.0);

        ui.columns(2, |cols| {
            if cols[0]
                .button(lang::t(
                    "Disk Temizliği",
                    "Disk Cleanup"
                ))
                .clicked()
            {
                *next_tab = Tab::Disk;
            }

            if cols[1]
                .button(lang::t(
                    "Risk Analizi",
                    "Risk Analysis"
                ))
                .clicked()
            {
                *next_tab = Tab::Risk;
            }

            if cols[0]
                .button(lang::t(
                    "Programlar",
                    "Programs"
                ))
                .clicked()
            {
                *next_tab = Tab::Programs;
            }

            if cols[1]
                .button(lang::t(
                    "Sistem Onarımı",
                    "System Repair"
                ))
                .clicked()
            {
                *next_tab = Tab::Repair;
            }
        });
    });
}
