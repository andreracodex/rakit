use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, TextEdit,
};

use crate::adb::{self, MdnsServiceKind};
use crate::device::select_device;

use super::{
    banner, draw_device_icon, draw_status_dot, t, BgMsg, RakitApp, Tab, AMBER, AMBER_BG,
    AMBER_BORDER, BG_CARD, BG_PANEL, BLUE, BORDER, GREEN, RED, RED_BG, RED_BORDER, TEXT_MUTED,
    TEXT_PRI,
};

impl RakitApp {
    pub(super) fn refresh_devices(&mut self) {
        if self.loading_devices {
            return;
        }
        self.loading_devices = true;
        self.last_poll = Instant::now();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::list_devices(&p))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DevicesDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn refresh_device_details(&mut self, serial: String) {
        if self.device_details_loading {
            return;
        }
        self.device_details_loading = true;
        self.device_details_error = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::fetch_device_details(&p, &serial))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceDetailsDone(serial, res));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_wireless_connect(&mut self) {
        let addr = self.wireless_addr.trim().to_string();
        if addr.is_empty() {
            self.device_tool_result = Some(Err(
                "Masukkan alamat IP:Port terlebih dahulu (contoh: 192.168.1.10:5555).".to_string(),
            ));
            return;
        }
        self.device_tool_busy = true;
        self.device_tool_status = Some(format!(
            "{} {}...",
            t(self.lang, "Menyambungkan ke", "Connecting to"),
            addr
        ));
        self.device_tool_result = None;
        self.pending_wireless_connect = Some(addr.clone());
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::wireless_connect(&p, &addr))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceToolDone(res, true));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_wireless_pair(&mut self) {
        let addr = self.wireless_pair_addr.trim().to_string();
        let code = self.wireless_pair_code.trim().to_string();
        if addr.is_empty() || code.is_empty() {
            self.device_tool_result =
                Some(Err("Masukkan IP:Port pairing dan kode 6 digit.".to_string()));
            return;
        }
        self.device_tool_busy = true;
        self.device_tool_status = Some(format!(
            "{} {}...",
            t(self.lang, "Memasangkan dengan", "Pairing with"),
            addr
        ));
        self.device_tool_result = None;
        self.pending_wireless_connect = None;
        self.save_config();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::wireless_pair(&p, &addr, &code))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceToolDone(res, true));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_wireless_disconnect(&mut self) {
        self.device_tool_busy = true;
        self.device_tool_status = Some(
            t(
                self.lang,
                "Memutus semua koneksi wireless...",
                "Disconnecting all wireless devices...",
            )
            .to_string(),
        );
        self.device_tool_result = None;
        self.pending_wireless_connect = None;
        self.save_config();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::wireless_disconnect(&p, None))
                .map(|s| {
                    if s.is_empty() {
                        "Semua perangkat wireless diputus.".to_string()
                    } else {
                        s
                    }
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceToolDone(res, true));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_wireless_scan(&mut self) {
        if self.wireless_scanning {
            return;
        }
        self.wireless_scanning = true;
        self.device_tool_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        let mut known = self.wireless_history.clone();
        let cur = self.wireless_addr.trim().to_string();
        if !cur.is_empty() && !known.contains(&cur) {
            known.push(cur);
        }
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::scan_wireless_devices(&p, &known))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::WirelessScanDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn refresh_avds(&mut self) {
        if self.avds_loading {
            return;
        }
        let Some(emu) = self.emulator_path.clone() else {
            self.avds.clear();
            return;
        };
        self.avds_loading = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = adb::list_avds(&emu).map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::AvdsDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_start_avd(&mut self, avd_name: String) {
        let Some(emu) = self.emulator_path.clone() else {
            return;
        };
        match adb::start_avd(&emu, &avd_name, self.avd_cold_boot) {
            Ok(()) => {
                self.device_tool_result = Some(Ok(format!(
                    "Emulator '{}' dijalankan (menunggu boot ADB...).",
                    avd_name
                )));
            }
            Err(e) => self.device_tool_result = Some(Err(e.to_string())),
        }
    }

    pub(super) fn run_screenshot(&mut self, serial: String, dest: PathBuf) {
        self.device_tool_busy = true;
        self.device_tool_status = Some(format!(
            "{} {}...",
            t(self.lang, "Mengambil screenshot", "Taking screenshot of"),
            serial
        ));
        self.device_tool_result = None;
        self.pending_wireless_connect = None;
        self.save_config();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::take_screenshot(&p, &serial, &dest))
                .map(|()| format!("Screenshot {} disimpan ke {}", serial, dest.display()))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceToolDone(res, false));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_bugreport(&mut self, serial: String, dest: PathBuf) {
        self.device_tool_busy = true;
        self.device_tool_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::create_bugreport(&p, &serial, &dest))
                .map(|()| format!("Bugreport {} disimpan ke {}", serial, dest.display()))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceToolDone(res, false));
            ctx.request_repaint();
        });
    }

    pub(super) fn start_screenrecord(&mut self, serial: String, dest: PathBuf) {
        if self.screenrecord_active {
            return;
        }
        let adb_path = match adb::find_adb(self.custom_adb_path.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                self.device_tool_result = Some(Err(e.to_string()));
                return;
            }
        };
        let remote_path = "/sdcard/rakit_rec.mp4".to_string();
        let child = match adb::start_screenrecord_process(&adb_path, &serial, &remote_path, Some(180)) {
            Ok(c) => c,
            Err(e) => {
                self.device_tool_result = Some(Err(e.to_string()));
                return;
            }
        };
        if let Ok(mut guard) = self.screenrecord_child.lock() {
            *guard = Some(child);
        }
        self.screenrecord_active = true;
        self.screenrecord_serial = Some(serial.clone());
        self.screenrecord_started_at = Some(Instant::now());
        self.screenrecord_dest = Some(dest.clone());
        self.device_tool_result = None;

        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let child_slot = Arc::clone(&self.screenrecord_child);
        thread::spawn(move || {
            loop {
                let done = if let Ok(mut guard) = child_slot.lock() {
                    if let Some(c) = guard.as_mut() {
                        matches!(c.try_wait(), Ok(Some(_)) | Err(_))
                    } else {
                        true
                    }
                } else {
                    true
                };
                if done {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            if let Ok(mut guard) = child_slot.lock() {
                if let Some(mut c) = guard.take() {
                    let _ = c.wait();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(350));
            let res = adb::pull_and_remove_remote_file(&adb_path, &serial, &remote_path, &dest)
                .map(|()| format!("Rekaman layar {} disimpan ke {}", serial, dest.display()))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ScreenRecordDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn stop_screenrecord(&mut self) {
        if !self.screenrecord_active {
            return;
        }
        let Some(serial) = self.screenrecord_serial.clone() else {
            return;
        };
        self.device_tool_busy = true;
        if let Ok(adb_path) = adb::find_adb(self.custom_adb_path.as_deref()) {
            thread::spawn(move || {
                adb::stop_screenrecord_on_device(&adb_path, &serial);
            });
        }
    }

    pub(super) fn run_mirror_scrcpy(&mut self, serial: String) {
        let Some(scrcpy) = self.scrcpy_path.clone() else {
            self.device_tool_result = Some(Err(t(
                self.lang,
                "scrcpy tidak ditemukan di PATH.",
                "scrcpy not found in PATH.",
            )
            .to_string()));
            return;
        };
        match adb::launch_scrcpy(&scrcpy, &serial) {
            Ok(()) => {
                self.device_tool_result = Some(Ok(format!("Mirroring {} (scrcpy) dibuka.", serial)));
            }
            Err(e) => {
                self.device_tool_result = Some(Err(e.to_string()));
            }
        }
    }

    pub(super) fn ui_devices(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(self.lang, "Perangkat", "Devices"))
                        .strong()
                        .size(17.0)
                        .color(TEXT_PRI),
                );
                ui.label(RichText::new("adb devices -l").monospace().size(12.0).color(TEXT_MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(t(self.lang, "Muat ulang", "Refresh")).clicked() {
                    self.refresh_devices();
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        if let Some(err) = &self.devices_error {
            banner(ui, RED_BG, RED_BORDER, RED, "[error]", err);
            ui.add_space(10.0);
            if self.doctor.adb_path.is_none() {
                self.ui_adb_missing_actions(ui);
            }
            ui.add_space(12.0);
        } else if self.devices.is_empty() {
            banner(
                ui,
                AMBER_BG,
                AMBER_BORDER,
                AMBER,
                t(self.lang, "[kosong]", "[empty]"),
                t(
                    self.lang,
                    "Tidak ada perangkat terdeteksi. Nyalakan emulator atau periksa kabel USB dan USB debugging.",
                    "No devices detected. Start an emulator or check your USB cable and USB debugging settings.",
                ),
            );
            ui.add_space(12.0);
        } else if self.devices.len() > 1 && self.selected_serial.is_none() {
            banner(
                ui,
                AMBER_BG,
                AMBER_BORDER,
                AMBER,
                t(self.lang, "[perlu --serial]", "[needs --serial]"),
                t(
                    self.lang,
                    "Lebih dari 1 perangkat terhubung tanpa --serial. Rakit menolak memilih otomatis. Pilih salah satu perangkat di bawah.",
                    "More than 1 device connected without --serial. Rakit refuses to auto-select. Pick one device below.",
                ),
            );
            ui.add_space(12.0);
        }

        if self.devices.is_empty() {
            if self.doctor.adb_path.is_some() {
                egui::ScrollArea::vertical()
                    .id_salt("devices_empty_scroll")
                    .show(ui, |ui| {
                        self.ui_wireless_adb_card(ui);
                        ui.add_space(12.0);
                        self.ui_emulator_avd_card(ui);
                    });
            }
            return;
        }

        let mut pick_serial: Option<Option<String>> = None;
        let mut open_logcat_serial: Option<String> = None;
        let mut screenshot_target: Option<String> = None;
        let mut record_target: Option<String> = None;
        let mut mirror_target: Option<String> = None;
        let mut stop_record = false;

        egui::ScrollArea::vertical()
            .id_salt("devices_main_scroll")
            .show(ui, |ui| {
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(6.0))
                    .show(ui, |ui| {
                        let table_w = ui.available_width();
                        Frame::none()
                            .fill(BG_CARD)
                            .inner_margin(Margin::symmetric(14.0, 9.0))
                            .show(ui, |ui| {
                                ui.set_width((table_w - 28.0).max(100.0));
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [175.0, 16.0],
                                        egui::Label::new(
                                            RichText::new("SERIAL").monospace().size(11.0).color(TEXT_MUTED),
                                        ),
                                    );
                                    ui.add_sized(
                                        [100.0, 16.0],
                                        egui::Label::new(
                                            RichText::new("STATUS").monospace().size(11.0).color(TEXT_MUTED),
                                        ),
                                    );
                                    ui.add_sized(
                                        [120.0, 16.0],
                                        egui::Label::new(
                                            RichText::new("MODEL").monospace().size(11.0).color(TEXT_MUTED),
                                        ),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(t(self.lang, "AKSI", "ACTIONS"))
                                                .monospace()
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                });
                            });

                        for (idx, d) in self.devices.iter().enumerate() {
                            if idx > 0 {
                                ui.separator();
                            }
                            let is_selected = self.selected_serial.as_deref() == Some(d.serial.as_str());
                            let row_fill = if is_selected {
                                Color32::from_rgb(20, 27, 36)
                            } else {
                                BG_PANEL
                            };
                            Frame::none()
                                .fill(row_fill)
                                .inner_margin(Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.set_width((table_w - 28.0).max(100.0));
                                    ui.horizontal_wrapped(|ui| {
                                        let form_factor = d.form_factor();
                                        ui.allocate_ui(egui::vec2(185.0, 20.0), |ui| {
                                            ui.horizontal(|ui| {
                                                draw_device_icon(ui, form_factor, TEXT_MUTED);
                                                ui.label(
                                                    RichText::new(&d.serial)
                                                        .monospace()
                                                        .size(12.5)
                                                        .color(TEXT_PRI),
                                                );
                                            });
                                        });

                                        let (dot, st_col) = match d.state.as_str() {
                                            "device" => (GREEN, GREEN),
                                            "unauthorized" => (AMBER, AMBER),
                                            _ => (RED, RED),
                                        };
                                        ui.allocate_ui(egui::vec2(100.0, 20.0), |ui| {
                                            ui.horizontal(|ui| {
                                                draw_status_dot(ui, dot);
                                                ui.label(
                                                    RichText::new(&d.state)
                                                        .monospace()
                                                        .size(12.5)
                                                        .color(st_col),
                                                );
                                            });
                                        });

                                        ui.add_sized(
                                            [120.0, 20.0],
                                            egui::Label::new(
                                                RichText::new(d.model.as_deref().unwrap_or("-"))
                                                    .monospace()
                                                    .size(12.5)
                                                    .color(TEXT_MUTED),
                                            ),
                                        );

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let is_rec_this = self.screenrecord_active
                                                && self.screenrecord_serial.as_deref()
                                                    == Some(d.serial.as_str());
                                            if is_rec_this {
                                                let elapsed = self
                                                    .screenrecord_started_at
                                                    .map(|s| s.elapsed().as_secs())
                                                    .unwrap_or(0);
                                                if ui
                                                    .button(
                                                        RichText::new(format!(
                                                            "{} ({}s)",
                                                            t(self.lang, "Hentikan", "Stop"),
                                                            elapsed
                                                        ))
                                                        .color(RED),
                                                    )
                                                    .clicked()
                                                {
                                                    stop_record = true;
                                                }
                                            } else if ui
                                                .add_enabled(
                                                    d.state == "device"
                                                        && !self.device_tool_busy
                                                        && !self.screenrecord_active,
                                                    egui::Button::new(t(
                                                        self.lang,
                                                        "Rekam",
                                                        "Record",
                                                    )),
                                                )
                                                .clicked()
                                            {
                                                record_target = Some(d.serial.clone());
                                            }

                                            if ui
                                                .add_enabled(
                                                    d.state == "device" && !self.device_tool_busy,
                                                    egui::Button::new(t(
                                                        self.lang,
                                                        "Tangkapan Layar",
                                                        "Screenshot",
                                                    )),
                                                )
                                                .clicked()
                                            {
                                                screenshot_target = Some(d.serial.clone());
                                            }
                                            if ui.button("Logcat").clicked() {
                                                open_logcat_serial = Some(d.serial.clone());
                                            }
                                            let mirror_btn = ui
                                                .add_enabled(
                                                    d.state == "device"
                                                        && self.scrcpy_path.is_some(),
                                                    egui::Button::new("Mirror"),
                                                )
                                                .on_disabled_hover_text(t(
                                                    self.lang,
                                                    "Pasang scrcpy di PATH untuk mengaktifkan Mirror",
                                                    "Install scrcpy in PATH to enable Mirror",
                                                ));
                                            if mirror_btn.clicked() {
                                                mirror_target = Some(d.serial.clone());
                                            }
                                            let pakai_lbl = if is_selected {
                                                t(self.lang, "Dipakai *", "Active *")
                                            } else {
                                                t(self.lang, "Pakai", "Use")
                                            };
                                            let pakai_btn = ui.button(pakai_lbl).on_hover_text(
                                                if is_selected {
                                                    t(
                                                        self.lang,
                                                        "Klik untuk nonaktifkan (--serial Auto)",
                                                        "Click to deactivate (--serial Auto)",
                                                    )
                                                } else {
                                                    t(
                                                        self.lang,
                                                        "Pilih perangkat ini (--serial)",
                                                        "Select this device (--serial)",
                                                    )
                                                },
                                            );
                                            if pakai_btn.clicked() {
                                                if is_selected {
                                                    pick_serial = Some(None);
                                                } else {
                                                    pick_serial = Some(Some(d.serial.clone()));
                                                }
                                            }
                                        });
                                    });
                                });
                        }
                    });

                ui.add_space(12.0);
                self.ui_device_details_card(ui);
                ui.add_space(12.0);
                self.ui_wireless_adb_card(ui);
                ui.add_space(12.0);
                self.ui_emulator_avd_card(ui);
            });

        if stop_record {
            self.stop_screenrecord();
        }
        if let Some(serial) = mirror_target {
            self.run_mirror_scrcpy(serial);
        }
        if let Some(next_serial) = pick_serial {
            self.selected_serial = next_serial.clone();
            if let Some(s) = next_serial {
                self.refresh_device_details(s);
            }
        }
        if let Some(s) = open_logcat_serial {
            self.selected_serial = Some(s);
            self.tab = Tab::Logcat;
        }
        if let Some(serial) = screenshot_target {
            if let Some(dest) = rfd::FileDialog::new()
                .add_filter("PNG Image", &["png"])
                .set_file_name(format!("screenshot-{}.png", serial))
                .save_file()
            {
                self.run_screenshot(serial, dest);
            }
        }
        if let Some(serial) = record_target {
            if let Some(dest) = rfd::FileDialog::new()
                .add_filter("MP4 Video", &["mp4"])
                .set_file_name(format!("record-{}.mp4", serial))
                .save_file()
            {
                self.start_screenrecord(serial, dest);
            }
        }
    }

    fn ui_device_details_card(&mut self, ui: &mut egui::Ui) {
        let active_dev = select_device(&self.devices, self.selected_serial.as_deref(), "devices")
            .ok()
            .cloned();
        let Some(dev) = active_dev else {
            return;
        };

        if !self.show_device_details {
            ui.horizontal(|ui| {
                if ui
                    .small_button(t(
                        self.lang,
                        "+ Tampilkan Info Detail Perangkat",
                        "+ Show Device Details",
                    ))
                    .clicked()
                {
                    self.show_device_details = true;
                }
            });
            return;
        }

        let needs_fetch = self
            .device_details
            .as_ref()
            .map(|d| d.serial != dev.serial)
            .unwrap_or(true);
        if needs_fetch && !self.device_details_loading && self.device_details_error.is_none() {
            self.refresh_device_details(dev.serial.clone());
        }

        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            t(self.lang, "Info Detail Perangkat", "Device Details"),
                            dev.serial
                        ))
                        .strong()
                        .size(13.5)
                        .color(TEXT_PRI),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(t(self.lang, "Tutup", "Hide")).small())
                            .clicked()
                        {
                            self.show_device_details = false;
                        }
                        let lbl = if self.device_details_loading {
                            t(self.lang, "Memuat...", "Loading...")
                        } else {
                            t(self.lang, "Muat ulang Info", "Refresh Info")
                        };
                        if ui
                            .add_enabled(!self.device_details_loading, egui::Button::new(lbl).small())
                            .clicked()
                        {
                            self.refresh_device_details(dev.serial.clone());
                        }
                        if ui
                            .add_enabled(
                                !self.device_tool_busy,
                                egui::Button::new(t(self.lang, "Buat Bugreport", "Create Bugreport")).small(),
                            )
                            .clicked()
                        {
                            if let Some(dest) = rfd::FileDialog::new()
                                .add_filter("ZIP Archive", &["zip"])
                                .set_file_name(format!("bugreport-{}.zip", dev.serial))
                                .save_file()
                            {
                                self.run_bugreport(dev.serial.clone(), dest);
                            }
                        }
                    });
                });
                ui.add_space(6.0);

                if let Some(err) = &self.device_details_error {
                    banner(ui, RED_BG, RED_BORDER, RED, "[error]", err);
                } else if let Some(info) = &self.device_details {
                    ui.columns(3, |cols| {
                        cols[0].label(
                            RichText::new(format!(
                                "Model: {} {}",
                                info.manufacturer, info.model
                            ))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_PRI),
                        );
                        cols[1].label(
                            RichText::new(format!(
                                "Android: {} (API {})",
                                info.android_version, info.sdk_version
                            ))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_PRI),
                        );
                        cols[2].label(
                            RichText::new(format!("ABI: {}", info.abi))
                                .monospace()
                                .size(12.0)
                                .color(TEXT_PRI),
                        );
                    });
                    ui.add_space(4.0);
                    ui.columns(3, |cols| {
                        cols[0].label(
                            RichText::new(format!("Screen: {} ({})", info.resolution, info.density))
                                .monospace()
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        cols[1].label(
                            RichText::new(format!(
                                "Wi-Fi IP: {}",
                                info.wifi_ip.as_deref().unwrap_or("-")
                            ))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                        cols[2].label(
                            RichText::new(format!(
                                "Battery: {}",
                                info.battery_level.as_deref().unwrap_or("-")
                            ))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });
                } else {
                    ui.label(
                        RichText::new(t(
                            self.lang,
                            "Mengambil detail perangkat...",
                            "Fetching device details...",
                        ))
                        .monospace()
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                }
            });
    }

    pub(super) fn ui_wireless_adb_card(&mut self, ui: &mut egui::Ui) {
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Wireless ADB (Wi-Fi)")
                            .strong()
                            .size(13.5)
                            .color(TEXT_PRI),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let scan_lbl = if self.wireless_scanning {
                            t(self.lang, "Memindai...", "Scanning...")
                        } else {
                            t(self.lang, "Pindai Jaringan", "Scan Network")
                        };
                        if ui
                            .add_enabled(
                                !self.wireless_scanning && !self.device_tool_busy,
                                egui::Button::new(scan_lbl).small(),
                            )
                            .clicked()
                        {
                            self.run_wireless_scan();
                        }
                    });
                });
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Connect:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.wireless_addr)
                            .hint_text("192.168.1.10:5555")
                            .font(FontId::monospace(12.0))
                            .desired_width(180.0),
                    );
                    if ui
                        .add_enabled(
                            !self.device_tool_busy,
                            egui::Button::new(t(self.lang, "Sambungkan", "Connect")),
                        )
                        .clicked()
                    {
                        self.run_wireless_connect();
                    }
                    if ui
                        .add_enabled(
                            !self.device_tool_busy,
                            egui::Button::new(t(self.lang, "Putuskan Semua", "Disconnect All")),
                        )
                        .clicked()
                    {
                        self.run_wireless_disconnect();
                    }
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Pairing:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        TextEdit::singleline(&mut self.wireless_pair_addr)
                            .hint_text("192.168.1.10:37123")
                            .font(FontId::monospace(12.0))
                            .desired_width(180.0),
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.wireless_pair_code)
                            .hint_text(t(self.lang, "Kode 6 digit", "6-digit code"))
                            .font(FontId::monospace(12.0))
                            .desired_width(110.0),
                    );
                    if ui
                        .add_enabled(
                            !self.device_tool_busy,
                            egui::Button::new(t(self.lang, "Pasangkan", "Pair")),
                        )
                        .clicked()
                    {
                        self.run_wireless_pair();
                    }
                });

                if !self.wireless_history.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(t(self.lang, "Riwayat:", "Recent:"))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        let hist = self.wireless_history.clone();
                        for addr in hist {
                            if ui
                                .selectable_label(
                                    self.wireless_addr == addr,
                                    RichText::new(&addr).monospace().size(11.5),
                                )
                                .clicked()
                            {
                                self.wireless_addr = addr;
                            }
                        }
                        if ui
                            .small_button(t(self.lang, "Bersihkan", "Clear"))
                            .clicked()
                        {
                            self.wireless_history.clear();
                            self.save_config();
                        }
                    });
                }

                if self.wireless_scan_done_once {
                    ui.add_space(8.0);
                    if self.wireless_discovered.is_empty() {
                        ui.label(
                            RichText::new(t(
                                self.lang,
                                "Tidak ada perangkat Wireless ADB ditemukan di jaringan (pastikan Wireless Debugging aktif).",
                                "No Wireless ADB devices found on the network (ensure Wireless Debugging is enabled).",
                            ))
                            .size(11.5)
                            .color(TEXT_MUTED),
                        );
                    } else {
                        let mut connect_now: Option<String> = None;
                        let mut fill_pair: Option<String> = None;
                        for item in &self.wireless_discovered {
                            Frame::none()
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(4.0))
                                .inner_margin(Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (tag, col) = match item.kind {
                                            MdnsServiceKind::Connect => ("CONNECT", GREEN),
                                            MdnsServiceKind::Pairing => ("PAIRING", AMBER),
                                            MdnsServiceKind::Tcp5555 => ("TCP:5555", BLUE),
                                        };
                                        ui.label(
                                            RichText::new(tag).monospace().strong().size(11.0).color(col),
                                        );
                                        ui.label(
                                            RichText::new(&item.addr).monospace().size(12.0).color(TEXT_PRI),
                                        );
                                        ui.label(
                                            RichText::new(format!("({})", item.name))
                                                .monospace()
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            match item.kind {
                                                MdnsServiceKind::Connect | MdnsServiceKind::Tcp5555 => {
                                                    if ui
                                                        .small_button(t(self.lang, "Sambungkan", "Connect"))
                                                        .clicked()
                                                    {
                                                        connect_now = Some(item.addr.clone());
                                                    }
                                                }
                                                MdnsServiceKind::Pairing => {
                                                    if ui
                                                        .small_button(t(self.lang, "Isi Pairing", "Fill Pair"))
                                                        .clicked()
                                                    {
                                                        fill_pair = Some(item.addr.clone());
                                                    }
                                                }
                                            }
                                        });
                                    });
                                });
                            ui.add_space(3.0);
                        }
                        if let Some(addr) = connect_now {
                            self.wireless_addr = addr;
                            self.run_wireless_connect();
                        }
                        if let Some(addr) = fill_pair {
                            self.wireless_pair_addr = addr;
                        }
                    }
                }

                if let Some(status) = &self.device_tool_status {
                    ui.add_space(8.0);
                    banner(ui, AMBER_BG, AMBER_BORDER, AMBER, "[...]", status);
                }
                if let Some(res) = &self.device_tool_result {
                    ui.add_space(8.0);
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
                }
            });
    }

    fn ui_emulator_avd_card(&mut self, ui: &mut egui::Ui) {
        if self.emulator_path.is_none() {
            return;
        }
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Android Emulator (AVD)")
                            .strong()
                            .size(13.5)
                            .color(TEXT_PRI),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let lbl = if self.avds_loading {
                            t(self.lang, "Memuat...", "Loading...")
                        } else {
                            t(self.lang, "Muat ulang AVD", "Refresh AVDs")
                        };
                        if ui
                            .add_enabled(!self.avds_loading, egui::Button::new(lbl).small())
                            .clicked()
                        {
                            self.refresh_avds();
                        }
                        ui.checkbox(&mut self.avd_cold_boot, "Cold Boot");
                    });
                });
                ui.add_space(6.0);

                if self.avds.is_empty() {
                    ui.label(
                        RichText::new(t(
                            self.lang,
                            "Tidak ada AVD ditemukan (buat AVD lewat Android Studio atau avdmanager).",
                            "No AVDs found (create an AVD via Android Studio or avdmanager).",
                        ))
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                } else {
                    let mut start_target: Option<String> = None;
                    for avd in &self.avds {
                        Frame::none()
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(avd).monospace().size(12.0).color(TEXT_PRI),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .small_button(t(self.lang, "Jalankan", "Start"))
                                            .clicked()
                                        {
                                            start_target = Some(avd.clone());
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                    if let Some(avd) = start_target {
                        self.run_start_avd(avd);
                    }
                }
            });
    }
}
