use std::path::PathBuf;
use std::thread;

use eframe::egui::{self, Color32, FontId, Frame, Margin, RichText, Rounding, Stroke, TextEdit};

use crate::adb;
use crate::device::select_device;

use super::{
    banner, t, BgMsg, RakitApp, AMBER, AMBER_BG, AMBER_BORDER, BG_PANEL, BORDER, GREEN, RED,
    RED_BG, RED_BORDER, TEXT_MUTED, TEXT_PRI,
};

impl RakitApp {
    pub(super) fn start_install(&mut self) {
        if self.installing {
            return;
        }
        let apk = PathBuf::from(self.apk_path.trim());
        if !apk.exists() {
            self.install_result = Some(Err(format!("Berkas APK tidak ditemukan: {}", apk.display())));
            return;
        }
        if !apk.is_file() {
            self.install_result = Some(Err(format!("Path bukan berkas yang valid: {}", apk.display())));
            return;
        }
        let dev = match select_device(
            &self.devices,
            self.selected_serial.as_deref(),
            &format!("install {}", apk.display()),
        ) {
            Ok(d) => d.clone(),
            Err(e) => {
                self.install_result = Some(Err(e.to_string()));
                return;
            }
        };

        self.installing = true;
        self.install_result = None;
        self.push_apk_history(&apk.display().to_string());
        let opts = adb::InstallOptions {
            allow_downgrade: self.apk_allow_downgrade,
            grant_permissions: self.apk_grant_permissions,
        };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::install_apk_with_options(&p, &dev.serial, &apk, opts))
                .map(|out| {
                    if out.is_empty() {
                        format!("Berhasil memasang {} ke {}.", apk.display(), dev.serial)
                    } else {
                        out
                    }
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::InstallDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn ui_install(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(t(self.lang, "Pasang APK", "Install APK"))
                .strong()
                .size(17.0)
                .color(TEXT_PRI),
        );
        ui.label(
            RichText::new("adb -s <SERIAL> install -r <FILE>")
                .monospace()
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        match select_device(&self.devices, self.selected_serial.as_deref(), "install <file.apk>") {
            Ok(dev) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Target:").color(TEXT_MUTED));
                    ui.label(RichText::new("●").size(9.0).color(GREEN));
                    ui.label(RichText::new(&dev.serial).monospace().color(TEXT_PRI));
                    if let Some(m) = &dev.model {
                        ui.label(RichText::new(format!("({})", m)).color(TEXT_MUTED));
                    }
                });
            }
            Err(e) => {
                banner(
                    ui,
                    AMBER_BG,
                    AMBER_BORDER,
                    AMBER,
                    t(self.lang, "[perangkat]", "[device]"),
                    &e.to_string(),
                );
            }
        }

        ui.add_space(14.0);
        ui.label(
            RichText::new(t(self.lang, "Berkas APK lokal", "Local APK file"))
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let edit = TextEdit::singleline(&mut self.apk_path)
                .hint_text(t(
                    self.lang,
                    "Contoh: app\\build\\outputs\\apk\\debug\\app-debug.apk",
                    "Example: app\\build\\outputs\\apk\\debug\\app-debug.apk",
                ))
                .font(FontId::monospace(12.5))
                .desired_width(ui.available_width() - 120.0);
            ui.add(edit);
            if ui.button(t(self.lang, "Pilih APK...", "Choose APK...")).clicked() {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("Android APK", &["apk"])
                    .pick_file()
                {
                    self.apk_path = file.display().to_string();
                    self.local_apk_info = None;
                }
            }
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut self.apk_allow_downgrade,
                t(self.lang, "Izinkan downgrade (-d)", "Allow downgrade (-d)"),
            );
            ui.checkbox(
                &mut self.apk_grant_permissions,
                t(
                    self.lang,
                    "Berikan semua izin runtime (-g)",
                    "Grant all runtime permissions (-g)",
                ),
            );
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let btn_text = if self.installing {
                t(self.lang, "Memasang...", "Installing...")
            } else {
                t(self.lang, "Pasang APK (-r)", "Install APK (-r)")
            };
            if ui.add_enabled(!self.installing, egui::Button::new(btn_text)).clicked() {
                self.start_install();
            }
            let inspect_lbl = if self.local_apk_inspecting {
                t(self.lang, "Memeriksa...", "Inspecting...")
            } else {
                t(self.lang, "Inspeksi APK", "Inspect APK")
            };
            if ui
                .add_enabled(!self.local_apk_inspecting, egui::Button::new(inspect_lbl))
                .clicked()
            {
                self.start_inspect_apk();
            }
            ui.label(
                RichText::new(t(
                    self.lang,
                    "Mendukung drag & drop file .apk ke jendela ini. Data aplikasi dipertahankan.",
                    "Supports .apk drag & drop onto this window. Existing app data is preserved.",
                ))
                .size(12.0)
                .color(TEXT_MUTED),
            );
        });

        if let Some(info_res) = &self.local_apk_info {
            ui.add_space(10.0);
            match info_res {
                Ok(info) => {
                    Frame::none()
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!(
                                    "Package: {}   |   v{} ({})   |   minSdk: {}   |   targetSdk: {}",
                                    info.package_name,
                                    info.version_name,
                                    info.version_code,
                                    if info.min_sdk.is_empty() { "-" } else { &info.min_sdk },
                                    if info.target_sdk.is_empty() { "-" } else { &info.target_sdk },
                                ))
                                .monospace()
                                .size(12.0)
                                .color(TEXT_PRI),
                            );
                        });
                }
                Err(err) => banner(ui, AMBER_BG, AMBER_BORDER, AMBER, "[aapt2]", err),
            }
        }

        ui.add_space(12.0);
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(t(
                            self.lang,
                            "Split APKs (install-multiple):",
                            "Split APKs (install-multiple):",
                        ))
                        .strong()
                        .size(12.5)
                        .color(TEXT_PRI),
                    );
                    if ui
                        .button(t(self.lang, "Pilih Banyak APK...", "Choose Multiple APKs..."))
                        .clicked()
                    {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Android APK", &["apk"])
                            .pick_files()
                        {
                            self.split_apks = files;
                        }
                    }
                    if !self.split_apks.is_empty() {
                        if ui
                            .add_enabled(
                                !self.installing,
                                egui::Button::new(format!(
                                    "{} ({})",
                                    t(self.lang, "Pasang Split APKs", "Install Split APKs"),
                                    self.split_apks.len()
                                )),
                            )
                            .clicked()
                        {
                            self.start_install_multiple();
                        }
                        if ui.small_button(t(self.lang, "Bersihkan", "Clear")).clicked() {
                            self.split_apks.clear();
                        }
                    }
                });
                if !self.split_apks.is_empty() {
                    ui.add_space(4.0);
                    for p in &self.split_apks {
                        ui.label(
                            RichText::new(format!("  • {}", p.display()))
                                .monospace()
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    }
                }
            });

        if !self.apk_history.is_empty() {
            ui.add_space(12.0);
            ui.label(
                RichText::new(t(self.lang, "APK Terakhir:", "Recent APKs:"))
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);
            let history = self.apk_history.clone();
            for item in history {
                if ui
                    .selectable_label(
                        self.apk_path == item,
                        RichText::new(&item).monospace().size(11.5),
                    )
                    .clicked()
                {
                    self.apk_path = item;
                }
            }
        }

        if let Some(res) = &self.install_result {
            ui.add_space(14.0);
            match res {
                Ok(msg) => banner(
                    ui,
                    Color32::from_rgb(15, 28, 20),
                    Color32::from_rgb(42, 95, 56),
                    GREEN,
                    "[sukses]",
                    msg,
                ),
                Err(err) => banner(ui, RED_BG, RED_BORDER, RED, "[gagal]", err),
            }
        }
    }

    fn start_inspect_apk(&mut self) {
        let apk = PathBuf::from(self.apk_path.trim());
        if !apk.is_file() {
            self.local_apk_info = Some(Err(format!(
                "Berkas APK tidak ditemukan: {}",
                apk.display()
            )));
            return;
        }
        let adb_path = self.doctor.adb_path.clone();
        let Some(aapt2) = adb::find_aapt2(adb_path.as_deref()) else {
            self.local_apk_info = Some(Err(t(
                self.lang,
                "aapt2 tidak ditemukan di PATH maupun Android SDK build-tools.",
                "aapt2 not found in PATH or Android SDK build-tools.",
            )
            .to_string()));
            return;
        };
        self.local_apk_inspecting = true;
        self.local_apk_info = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = adb::inspect_local_apk(&aapt2, &apk).map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::LocalApkInfoDone(res));
            ctx.request_repaint();
        });
    }

    fn start_install_multiple(&mut self) {
        if self.installing || self.split_apks.is_empty() {
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "install-multiple") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.install_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.installing = true;
        self.install_result = None;
        let apks = self.split_apks.clone();
        let opts = adb::InstallOptions {
            allow_downgrade: self.apk_allow_downgrade,
            grant_permissions: self.apk_grant_permissions,
        };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::install_multiple_apks(&p, &dev.serial, &apks, opts))
                .map(|out| {
                    if out.is_empty() {
                        format!("Berhasil memasang {} split APKs ke {}.", apks.len(), dev.serial)
                    } else {
                        out
                    }
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::InstallDone(res));
            ctx.request_repaint();
        });
    }
}
