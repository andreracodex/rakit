use std::thread;

use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, TextEdit,
};

use crate::adb::{self, ForwardDirection};
use crate::device::select_device;

use super::{
    banner, t, BgMsg, RakitApp, AMBER, AMBER_BG, AMBER_BORDER, BG_CARD, BG_PANEL, BORDER, GREEN,
    RED, RED_BG, RED_BORDER, TEXT_MUTED, TEXT_PRI,
};

impl RakitApp {
    pub(super) fn refresh_port_forwards(&mut self) {
        if self.port_forwards_loading {
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "reverse --list") {
            Ok(d) => d.clone(),
            Err(_) => {
                self.port_forwards.clear();
                return;
            }
        };
        self.port_forwards_loading = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::list_port_forwards(&p, &dev.serial))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::PortForwardsDone(res));
            ctx.request_repaint();
        });
    }

    fn run_add_port_forward(&mut self) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "reverse") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.tools_result = Some(Err(e.to_string()));
                return;
            }
        };
        let first = normalize_port_spec(&self.port_first);
        let second = normalize_port_spec(&self.port_second);
        if first.is_empty() || second.is_empty() {
            self.tools_result = Some(Err(t(
                self.lang,
                "Isi port asal dan tujuan (contoh: tcp:8080).",
                "Enter source and target ports (e.g. tcp:8080).",
            )
            .to_string()));
            return;
        }
        let dir = self.port_direction;
        self.tools_busy = true;
        self.tools_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::add_port_forward(&p, &dev.serial, dir, &first, &second)?;
                    Ok(format!("adb {} {} {} berhasil ditambahkan.", dir.as_cmd(), first, second))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ToolActionDone(res, true));
            ctx.request_repaint();
        });
    }

    fn run_remove_port_forward(&mut self, dir: ForwardDirection, first: String) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "reverse --remove") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.tools_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.tools_busy = true;
        self.tools_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::remove_port_forward(&p, &dev.serial, dir, &first)?;
                    Ok(format!("Aturan {} {} dihapus.", dir.as_cmd(), first))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ToolActionDone(res, true));
            ctx.request_repaint();
        });
    }

    fn run_remove_all_ports(&mut self, dir: ForwardDirection) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "reverse --remove-all") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.tools_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.tools_busy = true;
        self.tools_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::remove_all_port_forwards(&p, &dev.serial, dir)?;
                    Ok(format!("Semua aturan {} dihapus.", dir.as_cmd()))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ToolActionDone(res, true));
            ctx.request_repaint();
        });
    }

    fn run_send_deeplink(&mut self) {
        let uri = self.deeplink_uri.trim().to_string();
        if uri.is_empty() {
            self.tools_result = Some(Err(t(
                self.lang,
                "Masukkan URI deep link terlebih dahulu (contoh: myapp://home).",
                "Enter a deep link URI first (e.g. myapp://home).",
            )
            .to_string()));
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "am start") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.tools_result = Some(Err(e.to_string()));
                return;
            }
        };
        let pkg = self.deeplink_package.trim().to_string();
        let action = self.intent_action.trim().to_string();
        let comp = self.intent_component.trim().to_string();
        self.push_deeplink_history(&uri);
        self.tools_busy = true;
        self.tools_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    if action == "android.intent.action.VIEW" && comp.is_empty() {
                        adb::send_deep_link(&p, &dev.serial, &uri, Some(&pkg))
                    } else {
                        adb::send_custom_intent(
                            &p,
                            &dev.serial,
                            &action,
                            Some(&uri),
                            Some(&pkg),
                            Some(&comp),
                        )
                    }
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ToolActionDone(res, false));
            ctx.request_repaint();
        });
    }

    fn run_send_input_text(&mut self) {
        let text = self.input_text.clone();
        if text.is_empty() {
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "input text") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.tools_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.tools_busy = true;
        self.tools_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::send_input_text(&p, &dev.serial, &text)?;
                    Ok(format!("Teks dikirim ke {}.", dev.serial))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ToolActionDone(res, false));
            ctx.request_repaint();
        });
    }

    fn run_dev_toggle<F>(&mut self, ok_msg: String, op: F)
    where
        F: FnOnce(&std::path::Path, &str) -> Result<(), crate::error::RakitError> + Send + 'static,
    {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "shell") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.tools_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.tools_busy = true;
        self.tools_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    op(&p, &dev.serial)?;
                    Ok(ok_msg)
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ToolActionDone(res, false));
            ctx.request_repaint();
        });
    }

    pub(super) fn ui_tools(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Tools").strong().size(17.0).color(TEXT_PRI));
                ui.label(
                    RichText::new("Port Forwarding (adb reverse / forward) & Deep Link Tester")
                        .monospace()
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let lbl = if self.port_forwards_loading {
                    t(self.lang, "Memuat...", "Loading...")
                } else {
                    t(self.lang, "Muat ulang Port", "Refresh Ports")
                };
                if ui.add_enabled(!self.port_forwards_loading, egui::Button::new(lbl)).clicked() {
                    self.refresh_port_forwards();
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        if let Err(e) = select_device(&self.devices, self.selected_serial.as_deref(), "reverse --list") {
            banner(
                ui,
                AMBER_BG,
                AMBER_BORDER,
                AMBER,
                t(self.lang, "[perangkat]", "[device]"),
                &e.to_string(),
            );
            return;
        }

        if let Some(res) = &self.tools_result {
            match res {
                Ok(msg) => banner(
                    ui,
                    Color32::from_rgb(15, 28, 20),
                    Color32::from_rgb(42, 95, 56),
                    GREEN,
                    "[ok]",
                    msg,
                ),
                Err(err) => banner(ui, RED_BG, RED_BORDER, RED, "[error]", err),
            }
            ui.add_space(12.0);
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
        // Card 1: Port Forwarding
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Port Forwarding (adb reverse / adb forward)")
                        .strong()
                        .size(14.0)
                        .color(TEXT_PRI),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(t(
                        self.lang,
                        "Reverse: HP mengakses localhost PC (cocok untuk API lokal / Metro / Flutter). Forward: PC mengakses port di HP.",
                        "Reverse: device reaches PC localhost (great for local API / Metro / Flutter). Forward: PC reaches device port.",
                    ))
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut self.port_direction, ForwardDirection::Reverse, "reverse");
                    ui.radio_value(&mut self.port_direction, ForwardDirection::Forward, "forward");
                    ui.add_space(8.0);
                    ui.add(
                        TextEdit::singleline(&mut self.port_first)
                            .hint_text("tcp:8080")
                            .font(FontId::monospace(12.0))
                            .desired_width(110.0),
                    );
                    ui.label(RichText::new("→").color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.port_second)
                            .hint_text("tcp:8080")
                            .font(FontId::monospace(12.0))
                            .desired_width(110.0),
                    );
                    if ui
                        .add_enabled(!self.tools_busy, egui::Button::new(t(self.lang, "Tambah", "Add")))
                        .clicked()
                    {
                        self.run_add_port_forward();
                    }

                    ui.add_space(8.0);
                    for port in ["8080", "8081", "3000"] {
                        if ui.small_button(format!(":{}", port)).clicked() {
                            self.port_first = format!("tcp:{}", port);
                            self.port_second = format!("tcp:{}", port);
                        }
                    }
                });

                ui.add_space(10.0);
                if self.port_forwards.is_empty() {
                    ui.label(
                        RichText::new(t(
                            self.lang,
                            "Belum ada aturan port forwarding aktif.",
                            "No active port forwarding rules.",
                        ))
                        .monospace()
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                } else {
                    let mut remove_one: Option<(ForwardDirection, String)> = None;
                    for rule in &self.port_forwards {
                        Frame::none()
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(rule.direction.as_cmd())
                                            .monospace()
                                            .size(11.5)
                                            .color(AMBER),
                                    );
                                    ui.label(
                                        RichText::new(format!("{}  →  {}", rule.first, rule.second))
                                            .monospace()
                                            .size(12.0)
                                            .color(TEXT_PRI),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button(t(self.lang, "Hapus", "Remove")).clicked() {
                                            remove_one = Some((rule.direction, rule.first.clone()));
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                    if let Some((dir, first)) = remove_one {
                        self.run_remove_port_forward(dir, first);
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !self.tools_busy,
                                egui::Button::new(t(
                                    self.lang,
                                    "Hapus Semua Reverse",
                                    "Clear Reverse All",
                                )),
                            )
                            .clicked()
                        {
                            self.run_remove_all_ports(ForwardDirection::Reverse);
                        }
                        if ui
                            .add_enabled(
                                !self.tools_busy,
                                egui::Button::new(t(
                                    self.lang,
                                    "Hapus Semua Forward",
                                    "Clear Forward All",
                                )),
                            )
                            .clicked()
                        {
                            self.run_remove_all_ports(ForwardDirection::Forward);
                        }
                    });
                }
            });

        ui.add_space(14.0);

        // Card 2: Deep Link & Intent Tester
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Deep Link & Intent Tester")
                        .strong()
                        .size(14.0)
                        .color(TEXT_PRI),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("URI / Data :").monospace().size(12.0).color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.deeplink_uri)
                            .hint_text("myapp://product/42  atau  https://example.com/open")
                            .font(FontId::monospace(12.0))
                            .desired_width(ui.available_width() - 20.0),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Package    :").monospace().size(12.0).color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.deeplink_package)
                            .hint_text(t(self.lang, "Opsional (com.example.app)", "Optional (com.example.app)"))
                            .font(FontId::monospace(12.0))
                            .desired_width(210.0),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("Action:").monospace().size(12.0).color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.intent_action)
                            .hint_text("android.intent.action.VIEW")
                            .font(FontId::monospace(12.0))
                            .desired_width(220.0),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Component  :").monospace().size(12.0).color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.intent_component)
                            .hint_text(t(
                                self.lang,
                                "Opsional (com.example/.MainActivity)",
                                "Optional (com.example/.MainActivity)",
                            ))
                            .font(FontId::monospace(12.0))
                            .desired_width(300.0),
                    );
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Kirim Deep Link / Intent", "Send Deep Link / Intent")),
                        )
                        .clicked()
                    {
                        self.run_send_deeplink();
                    }
                });

                if !self.deeplink_history.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(t(self.lang, "Riwayat:", "Recent:"))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        let hist = self.deeplink_history.clone();
                        for uri in hist {
                            if ui
                                .selectable_label(
                                    self.deeplink_uri == uri,
                                    RichText::new(&uri).monospace().size(11.5),
                                )
                                .clicked()
                            {
                                self.deeplink_uri = uri;
                            }
                        }
                    });
                }
            });

        ui.add_space(14.0);

        // Card 3: Input Text
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(t(
                        self.lang,
                        "Kirim Teks ke Perangkat (adb shell input text)",
                        "Send Text to Device (adb shell input text)",
                    ))
                    .strong()
                    .size(14.0)
                    .color(TEXT_PRI),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        TextEdit::singleline(&mut self.input_text)
                            .hint_text(t(
                                self.lang,
                                "Ketik teks/URL/password lalu tekan Enter atau klik Kirim...",
                                "Type text/URL/password then press Enter or click Send...",
                            ))
                            .font(FontId::monospace(12.0))
                            .desired_width(ui.available_width() - 100.0),
                    );
                    let enter_pressed = resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (enter_pressed
                        || ui
                            .add_enabled(
                                !self.tools_busy,
                                egui::Button::new(t(self.lang, "Kirim", "Send")),
                            )
                            .clicked())
                        && !self.input_text.is_empty()
                    {
                        self.run_send_input_text();
                    }
                });
            });

        ui.add_space(14.0);

        // Card 4: Developer Toggles
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(t(self.lang, "Developer Toggles", "Developer Toggles"))
                        .strong()
                        .size(14.0)
                        .color(TEXT_PRI),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Dark Mode:").size(12.0).color(TEXT_MUTED));
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Aktif", "On")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Dark Mode diaktifkan.", "Dark Mode enabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_dark_mode(adb, s, true));
                    }
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Nonaktif", "Off")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Dark Mode dinonaktifkan.", "Dark Mode disabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_dark_mode(adb, s, false));
                    }

                    ui.add_space(12.0);
                    ui.label(RichText::new(t(self.lang, "Animasi:", "Animations:")).size(12.0).color(TEXT_MUTED));
                    if ui
                        .add_enabled(!self.tools_busy, egui::Button::new("0x"))
                        .clicked()
                    {
                        let msg = t(self.lang, "Skala animasi diatur ke 0x.", "Animation scale set to 0x.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_animation_scale(adb, s, "0"));
                    }
                    if ui
                        .add_enabled(!self.tools_busy, egui::Button::new("1x"))
                        .clicked()
                    {
                        let msg = t(self.lang, "Skala animasi diatur ke 1x.", "Animation scale set to 1x.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_animation_scale(adb, s, "1"));
                    }
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Layout Bounds:").size(12.0).color(TEXT_MUTED));
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Tampilkan", "Show")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Layout bounds ditampilkan.", "Layout bounds enabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_layout_bounds(adb, s, true));
                    }
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Sembunyikan", "Hide")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Layout bounds disembunyikan.", "Layout bounds disabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_layout_bounds(adb, s, false));
                    }

                    ui.add_space(12.0);
                    ui.label(RichText::new("Wi-Fi:").size(12.0).color(TEXT_MUTED));
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Nyalakan", "Enable")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Wi-Fi perangkat dinyalakan.", "Device Wi-Fi enabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_wifi_enabled(adb, s, true));
                    }
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Matikan", "Disable")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Wi-Fi perangkat dimatikan.", "Device Wi-Fi disabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_wifi_enabled(adb, s, false));
                    }

                    ui.add_space(12.0);
                    ui.label(RichText::new("Mobile Data:").size(12.0).color(TEXT_MUTED));
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Nyalakan", "Enable")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Mobile Data dinyalakan.", "Mobile Data enabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_mobile_data_enabled(adb, s, true));
                    }
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Matikan", "Disable")),
                        )
                        .clicked()
                    {
                        let msg = t(self.lang, "Mobile Data dimatikan.", "Mobile Data disabled.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_mobile_data_enabled(adb, s, false));
                    }
                });

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(t(self.lang, "Simulasi Baterai:", "Battery Simulation:"))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    ui.add(egui::Slider::new(&mut self.battery_sim_level, 0..=100).suffix("%"));
                    if ui
                        .add_enabled(
                            !self.tools_busy,
                            egui::Button::new(t(self.lang, "Atur Level", "Set Level")),
                        )
                        .clicked()
                    {
                        let lvl = self.battery_sim_level;
                        let msg = format!(
                            "{} {}%.",
                            t(self.lang, "Level baterai simulasi diatur ke", "Simulated battery level set to"),
                            lvl
                        );
                        self.run_dev_toggle(msg, move |adb, s| adb::set_battery_level(adb, s, lvl));
                    }
                    if ui
                        .add_enabled(!self.tools_busy, egui::Button::new("Unplug"))
                        .clicked()
                    {
                        let msg = t(self.lang, "Status baterai diatur ke unplug.", "Battery set to unplugged.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::set_battery_unplug(adb, s));
                    }
                    if ui
                        .add_enabled(!self.tools_busy, egui::Button::new("Reset"))
                        .clicked()
                    {
                        let msg = t(self.lang, "Simulasi baterai direset.", "Battery simulation reset.").to_string();
                        self.run_dev_toggle(msg, |adb, s| adb::reset_battery(adb, s));
                    }
                });
            });
        });
    }
}

fn normalize_port_spec(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        format!("tcp:{}", trimmed)
    } else {
        trimmed.to_string()
    }
}
