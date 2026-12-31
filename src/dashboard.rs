use eframe::egui::{self, Color32, RichText};
 
use crate::{
    fb, lang, pal, rate, Snapshot, Tab,
};
 
fn metric_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    subtitle: &str,
    progress: Option<f32>,
    color: Color32,
) {
    crate::card(ui).show(ui, |ui| {
        ui.set_min_width(220.0);
 
        ui.label(
            RichText::new(title)
                .size(14.0)
                .weak()
        );
 
        ui.add_space(6.0);
 
        ui.label(
            RichText::new(value)
                .size(27.0)
                .strong()
                .color(color)
        );
 
        ui.add_space(5.0);
 
        if let Some(p) = progress {
            ui.add(
                egui::ProgressBar::new(p.clamp(0.0, 1.0))
                    .fill(color)
                    .desired_width(ui.available_width())
            );
        }
 
        ui.add_space(4.0);
 
        ui.label(
            RichText::new(subtitle)
                .size(12.0)
                .weak()
        );
    });
}
 
fn action_button(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    target: Tab,
    next_tab: &mut Tab,
) {
    crate::card(ui).show(ui, |ui| {
        ui.set_min_width(220.0);
 
        if ui
            .add_sized(
                [ui.available_width(), 34.0],
                egui::Button::new(
                    RichText::new(title).strong()
                )
            )
            .clicked()
        {
            *next_tab = target;
        }
 
        ui.add_space(4.0);
 
        ui.label(
            RichText::new(description)
                .size(12.0)
                .weak()
        );
    });
}
 
pub fn show(
    ui: &mut egui::Ui,
    s: &Snapshot,
    next_tab: &mut Tab,
) {
    let colors = pal(ui);
 
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
 
            ui.add_space(10.0);
 
            ui.heading(
                RichText::new(
                    lang::t(
                        "HFix Kontrol Merkezi",
                        "HFix Control Center"
                    )
                )
                .size(28.0)
                .strong()
            );
 
            ui.label(
                lang::t(
                    "Bilgisayarınızın durumunu izleyin ve bakım araçlarını yönetin.",
                    "Monitor your computer and manage maintenance tools."
                )
            );
 
            ui.add_space(18.0);
 
            ui.heading(
                lang::t("Sistem Durumu", "System Status")
            );
 
            ui.add_space(10.0);
 
            let cpu = (s.cpu / 100.0).clamp(0.0, 1.0);
 
            let memory = if s.mem_total > 0 {
                (s.mem_used as f32 / s.mem_total as f32)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
 
            ui.columns(2, |cols| {
 
                metric_card(
                    &mut cols[0],
                    "CPU",
                    &format!("{:.1}%", s.cpu),
                    &format!("{} MHz", s.freq),
                    Some(cpu),
                    crate::heat(colors, s.cpu, 60.0, 85.0),
                );
 
                metric_card(
                    &mut cols[1],
                    lang::t("Bellek", "Memory"),
                    &format!("{:.1}%", memory * 100.0),
                    &format!(
                        "{} / {}",
                        fb(s.mem_used as f64),
                        fb(s.mem_total as f64)
                    ),
                    Some(memory),
                    crate::heat(
                        colors,
                        memory * 100.0,
                        70.0,
                        90.0
                    ),
                );
            });
 
            ui.add_space(12.0);
 
            ui.columns(2, |cols| {
 
                metric_card(
                    &mut cols[0],
                    lang::t("İndirme", "Download"),
                    &format!("{}", crate::zero(rate(s.net_down))),
                    lang::t(
                        "Anlık ağ indirme hızı",
                        "Current download speed"
                    ),
                    None,
                    colors.blue,
                );
 
                metric_card(
                    &mut cols[1],
                    lang::t("Yükleme", "Upload"),
                    &format!("{}", crate::zero(rate(s.net_up))),
                    lang::t(
                        "Anlık ağ yükleme hızı",
                        "Current upload speed"
                    ),
                    None,
                    colors.green,
                );
            });
 
            ui.add_space(20.0);
 


            ui.heading(
                lang::t("Sistem Bilgileri", "System Information")
            );

            ui.add_space(10.0);

            let hfix_system_card_width = ui.available_width();
                crate::card(ui).show(ui, |ui| {
                    ui.set_min_width(
                        (hfix_system_card_width - 24.0).max(220.0)
                    );

                let computer = std::env::var("COMPUTERNAME")
                    .unwrap_or_else(|_| "-".to_string());

                ui.label(format!(
                    "{}: {}",
                    lang::t("Bilgisayar", "Computer"),
                    computer
                ));

                let info = ui.ctx().data_mut(|data| {
                    let id = egui::Id::new("hfix_cached_system_info");
                    if let Some(info) = data.get_temp::<crate::systeminfo::SystemInfo>(id) {
                        info
                    } else {
                        let info = crate::systeminfo::collect();
                        data.insert_temp(id, info.clone());
                        info
                    }
                });

                ui.label(format!(
                    "{}: {}",
                    lang::t("İşletim sistemi", "Operating System"),
                    info.windows
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("İşlemci modeli", "CPU Model"),
                    info.cpu
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("Mimari", "Architecture"),
                    info.architecture
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("İşlemci frekansı", "CPU Frequency"),
                    s.freq
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("Toplam RAM", "Total RAM"),
                    fb(s.mem_total as f64)
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("Ekran kartı", "Graphics Card"),
                    if s.gpu.is_empty() {
                        "-"
                    } else {
                        &s.gpu
                    }
                ));

                ui.label(format!(
                    "{}: {}",
                    lang::t("Yönetici yetkisi", "Administrator"),
                    if s.admin {
                        lang::t("Var", "Yes")
                    } else {
                        lang::t("Yok", "No")
                    }
                ));

            });

            ui.add_space(20.0);



            ui.heading(
                lang::t(
                    "Donanım Tanılama",
                    "Hardware Diagnostics"
                )
            );

            ui.add_space(10.0);

            let scan_id = egui::Id::new("hfix_hardware_scan");

            let shared = ui.ctx().data_mut(|data| {
                if let Some(state) =
                    data.get_temp::<crate::hardware::SharedScan>(scan_id)
                {
                    state
                } else {
                    let state = crate::hardware::new_scan();

                    data.insert_temp(scan_id, state.clone());

                    crate::hardware::start_scan(
                        state.clone(),
                        ui.ctx().clone()
                    );

                    state
                }
            });

            let state = shared.lock()
                .map(|s| s.clone())
                .unwrap_or_default();

            if state.running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        lang::t(
                            "Donanım bilgileri taranıyor...",
                            "Scanning hardware information..."
                        )
                    );
                });
            }

            if let Some(error) = &state.error {
                ui.colored_label(
                    colors.orange,
                    error
                );
            }

            if state.completed {
                for disk in &state.disks {
                    let card_width = ui.available_width();
                    crate::card(ui).show(ui, |ui| {
                        ui.set_min_width((card_width - 24.0).max(220.0));
                        ui.label(
                            RichText::new(&disk.name)
                                .strong()
                                .size(16.0)
                        );

                        ui.label(format!(
                            "{}: {}",
                            lang::t("Tür", "Type"),
                            disk.media_type
                        ));

                        ui.label(format!(
                            "{}: {}",
                            lang::t("Kapasite", "Capacity"),
                            disk.size
                        ));

                        let level =
                            crate::hardware::health_level(&disk.health);

                        let color = match level {
                            crate::hardware::HealthLevel::Healthy => colors.green,
                            crate::hardware::HealthLevel::Warning => colors.orange,
                            crate::hardware::HealthLevel::Critical => colors.red,
                            crate::hardware::HealthLevel::Unknown => ui.visuals().text_color(),
                        };

                        ui.colored_label(
                            color,
                            format!(
                                "{}: {}",
                                lang::t("Durum", "Status"),
                                disk.health
                            )
                        );

                        match level {
                            crate::hardware::HealthLevel::Healthy => {
                                ui.label(
                                    lang::t(
                                        "Windows bu diski sağlıklı bildiriyor.",
                                        "Windows reports this disk as healthy."
                                    )
                                );
                            }

                            crate::hardware::HealthLevel::Warning => {
                                ui.colored_label(
                                    colors.orange,
                                    lang::t(
                                        "Disk durumunu kontrol edin ve önemli dosyalarınızı yedekleyin.",
                                        "Check disk status and back up important files."
                                    )
                                );
                            }

                            crate::hardware::HealthLevel::Critical => {
                                ui.colored_label(
                                    colors.red,
                                    lang::t(
                                        "Kritik disk uyarısı! Önemli verilerinizi yedekleyin.",
                                        "Critical disk warning! Back up important data."
                                    )
                                );
                            }

                            crate::hardware::HealthLevel::Unknown => {
                                ui.label(
                                    lang::t(
                                        "Disk sağlığı doğrulanamadı.",
                                        "Disk health could not be verified."
                                    )
                                );
                            }
                        }
                    });

                    ui.add_space(8.0);
                }
            }

            if ui.add_enabled(
                !state.running,
                egui::Button::new(
                    lang::t(
                        "Donanımı Yeniden Tara",
                        "Rescan Hardware"
                    )
                )
            ).clicked() {
                crate::hardware::start_scan(
                    shared.clone(),
                    ui.ctx().clone()
                );
            }

            ui.add_space(20.0);

            ui.heading(
                lang::t("Disk Durumu", "Disk Status")
            );

            ui.add_space(10.0);

            for (name, total, free) in crate::clean::drives() {
                if total == 0 {
                    continue;
                }

                let used = total.saturating_sub(free);
                let ratio = (used as f32 / total as f32)
                    .clamp(0.0, 1.0);

                let color = crate::heat(
                    colors,
                    ratio * 100.0,
                    75.0,
                    90.0
                );

                crate::card(ui).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&name)
                                .size(17.0)
                                .strong()
                        );

                        ui.label(format!(
                            "{} / {}",
                            fb(used as f64),
                            fb(total as f64)
                        ));
                    });

                    ui.add_space(6.0);

                    ui.add(
                        egui::ProgressBar::new(ratio)
                            .fill(color)
                            .show_percentage()
                            .desired_width(ui.available_width())
                    );

                    ui.add_space(4.0);

                    ui.label(format!(
                        "{}: {}",
                        lang::t("Boş alan", "Free space"),
                        fb(free as f64)
                    ));

                    if ratio >= 0.85 {
                        ui.colored_label(
                            colors.orange,
                            lang::t(
                                "Disk doluluk oranı yüksek.",
                                "Disk usage is high."
                            )
                        );
                    }
                });

                ui.add_space(8.0);
            }

            if ui.button(
                lang::t(
                    "Disk Temizliğini Aç",
                    "Open Disk Cleanup"
                )
            ).clicked() {
                *next_tab = Tab::Disk;
            }

            ui.add_space(20.0);

            ui.heading(
                lang::t("Canlı Performans", "Live Performance")
            );
 
            ui.add_space(8.0);
 
            crate::card(ui).show(ui, |ui| {
                ui.label(
                    lang::t("İşlemci kullanımı", "CPU Usage")
                );
 
                crate::chart(
                    ui,
                    &s.cpu_hist,
                    colors.blue,
                    440.0,
                    65.0
                );
 
                ui.add_space(8.0);
 
                ui.label(
                    lang::t("Bellek kullanımı", "Memory Usage")
                );
 
                crate::chart(
                    ui,
                    &s.mem_hist,
                    colors.green,
                    440.0,
                    65.0
                );
            });
 
            ui.add_space(20.0);
 
            ui.heading(
                lang::t("Güvenlik Durumu", "Security Status")
            );
 
            ui.add_space(8.0);
 
            crate::card(ui).show(ui, |ui| {
 
                if s.suspicious > 0 {
                    ui.colored_label(
                        colors.red,
                        format!(
                            "{} {}",
                            s.suspicious,
                            lang::t(
                                "şüpheli süreç tespit edildi",
                                "suspicious processes detected"
                            )
                        )
                    );
                } else {
                    ui.colored_label(
                        colors.green,
                        lang::t(
                            "Şüpheli süreç bildirilmedi",
                            "No suspicious processes reported"
                        )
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
                        )
                    );
                }
 
                if ui.button(
                    lang::t(
                        "Risk Analizini Aç",
                        "Open Risk Analysis"
                    )
                ).clicked() {
                    *next_tab = Tab::Risk;
                }
            });
 
            ui.add_space(20.0);
 

            ui.heading(
                lang::t("Sistem Raporu", "System Report")
            );

            ui.add_space(8.0);

            crate::card(ui).show(ui, |ui| {
                ui.label(
                    lang::t(
                        "Bilgisayarınızın mevcut durumunu raporlayın.",
                        "Generate a report of your computer's current status."
                    )
                );

                ui.add_space(8.0);

                if ui.button(
                    lang::t(
                        "Raporu Kaydet",
                        "Save Report"
                    )
                ).clicked() {
                    match crate::report::create(s) {
                        Ok(path) => {
                            ui.ctx().data_mut(|data| {
                                data.insert_temp(
                                    egui::Id::new("hfix_report_status"),
                                    path
                                );
                            });
                        }
                        Err(e) => {
                            ui.ctx().data_mut(|data| {
                                data.insert_temp(
                                    egui::Id::new("hfix_report_status"),
                                    e
                                );
                            });
                        }
                    }
                }

                let status = ui.ctx().data(|data| {
                    data.get_temp::<String>(
                        egui::Id::new("hfix_report_status")
                    )
                });

                if let Some(status) = status {
                    ui.label(status);
                }
            });

            ui.add_space(20.0);



            ui.heading(
                lang::t("Bildirim Merkezi", "Notification Center")
            );

            ui.add_space(8.0);

            crate::notifications::show(ui, s, next_tab);

            ui.add_space(20.0);

            ui.heading(
                lang::t("Hızlı İşlemler", "Quick Actions")
            );
 
            ui.add_space(10.0);
 
            ui.columns(2, |cols| {
 
                action_button(
                    &mut cols[0],
                    lang::t(
                        "Disk Temizliği",
                        "Disk Cleanup"
                    ),
                    lang::t(
                        "Gereksiz dosyaları analiz edin",
                        "Analyze unnecessary files"
                    ),
                    Tab::Disk,
                    next_tab,
                );
 
                action_button(
                    &mut cols[1],
                    lang::t(
                        "Program Yönetimi",
                        "Program Management"
                    ),
                    lang::t(
                        "Yüklü programları görüntüleyin",
                        "View installed applications"
                    ),
                    Tab::Programs,
                    next_tab,
                );
 
                action_button(
                    &mut cols[0],
                    lang::t(
                        "Yüklü Programlar",
                        "Installed Programs"
                    ),
                    lang::t(
                        "Programları yönetin",
                        "Manage applications"
                    ),
                    Tab::Programs,
                    next_tab,
                );
 
                action_button(
                    &mut cols[1],
                    lang::t(
                        "Sistem Onarımı",
                        "System Repair"
                    ),
                    lang::t(
                        "Windows onarım araçlarını açın",
                        "Open Windows repair tools"
                    ),
                    Tab::Repair,
                    next_tab,
                );
            });
 
            ui.add_space(20.0);
        });
}
