use std::thread;

use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Rounding, Stroke};

use crate::adb;
use crate::reverse;

use super::{
    banner, t, BgMsg, DoctorState, RakitApp, BG_CARD, BG_PANEL, BORDER, GREEN, RED, RED_BG,
    RED_BORDER, TEXT_MUTED, TEXT_PRI,
};

impl RakitApp {
    pub(super) fn refresh_doctor(&self) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let mut st = DoctorState {
                scrcpy_path: adb::find_scrcpy(),
                jadx_gui_path: reverse::find_jadx_gui(),
                jadx_cli_path: reverse::find_jadx_cli(),
                apktool_path: reverse::find_apktool(),
                ..Default::default()
            };
            match adb::find_adb(custom_adb.as_deref()) {
                Ok(path) => {
                    st.adb_path = Some(path.clone());
                    st.emulator_path = adb::find_emulator(Some(&path));
                    match adb::adb_version(&path) {
                        Ok(ver) => {
                            let lines: Vec<String> = ver
                                .lines()
                                .map(str::trim)
                                .filter(|l| !l.is_empty())
                                .map(str::to_string)
                                .collect();
                            st.adb_version_short = lines.iter().find_map(|l| {
                                l.strip_prefix("Version ").map(|v| {
                                    v.split('-').next().unwrap_or(v).trim().to_string()
                                })
                            });
                            st.adb_version_lines = lines;
                        }
                        Err(e) => {
                    st.emulator_path = adb::find_emulator(None);
                    st.error = Some(e.to_string());
                }
                    }
                    match adb::check_server_connection(&path) {
                        Ok(()) => st.server_ok = true,
                        Err(e) => {
                    st.emulator_path = adb::find_emulator(None);
                    st.error = Some(e.to_string());
                }
                    }
                }
                Err(e) => {
                    st.emulator_path = adb::find_emulator(None);
                    st.error = Some(e.to_string());
                }
            }
            let _ = tx.send(BgMsg::DoctorDone(st));
            ctx.request_repaint();
        });
    }

    pub(super) fn restart_adb_server(&mut self) {
        if self.restarting_server {
            return;
        }
        self.restarting_server = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let mut st = DoctorState {
                scrcpy_path: adb::find_scrcpy(),
                jadx_gui_path: reverse::find_jadx_gui(),
                jadx_cli_path: reverse::find_jadx_cli(),
                apktool_path: reverse::find_apktool(),
                ..Default::default()
            };
            match adb::find_adb(custom_adb.as_deref()) {
                Ok(path) => {
                    st.adb_path = Some(path.clone());
                    st.emulator_path = adb::find_emulator(Some(&path));
                    if let Err(e) = adb::restart_server(&path) {
                        st.error = Some(e.to_string());
                    } else {
                        st.server_ok = true;
                    }
                    if let Ok(ver) = adb::adb_version(&path) {
                        let lines: Vec<String> = ver
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .map(str::to_string)
                            .collect();
                        st.adb_version_short = lines.iter().find_map(|l| {
                            l.strip_prefix("Version ").map(|v| {
                                v.split('-').next().unwrap_or(v).trim().to_string()
                            })
                        });
                        st.adb_version_lines = lines;
                    }
                }
                Err(e) => {
                    st.emulator_path = adb::find_emulator(None);
                    st.error = Some(e.to_string());
                }
            }
            let _ = tx.send(BgMsg::ServerRestarted(st));
            ctx.request_repaint();
        });
    }

    pub(super) fn ui_doctor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Doctor").strong().size(17.0).color(TEXT_PRI));
                ui.label(
                    RichText::new(t(
                        self.lang,
                        "Pemeriksaan ADB otomatis & koneksi server",
                        "Automatic ADB discovery & server connection check",
                    ))
                    .monospace()
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(t(self.lang, "Jalankan Doctor", "Run Doctor")).clicked() {
                    self.refresh_doctor();
                }
                let restart_lbl = if self.restarting_server {
                    t(self.lang, "Merestart...", "Restarting...")
                } else {
                    t(self.lang, "Restart Server ADB", "Restart ADB Server")
                };
                if ui
                    .add_enabled(!self.restarting_server, egui::Button::new(restart_lbl))
                    .clicked()
                {
                    self.restart_adb_server();
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let not_found_lbl = t(self.lang, "Tidak ditemukan", "Not found");
                let path_str = self
                    .doctor
                    .adb_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| not_found_lbl.to_string());
                let path_col = if self.doctor.adb_path.is_some() { GREEN } else { RED };

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(self.lang, "Lokasi ADB   :", "ADB Location :"))
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                    ui.label(RichText::new(path_str).monospace().color(path_col));
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(self.lang, "Server ADB   :", "ADB Server   :"))
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                    let (st, col) = if self.doctor.server_ok {
                        (t(self.lang, "Terhubung", "Connected"), GREEN)
                    } else {
                        (t(self.lang, "Belum terhubung", "Not connected"), RED)
                    };
                    ui.label(RichText::new(st).monospace().color(col));
                });

                if !self.doctor.adb_version_lines.is_empty() {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(t(self.lang, "Versi ADB:", "ADB Version:"))
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                    for line in &self.doctor.adb_version_lines {
                        ui.label(
                            RichText::new(format!("  {}", line))
                                .monospace()
                                .size(12.0)
                                .color(TEXT_PRI),
                        );
                    }
                }
                if let Some(err) = &self.doctor.error {
                    ui.add_space(10.0);
                    banner(ui, RED_BG, RED_BORDER, RED, "[error]", err);
                }
                if self.doctor.adb_path.is_none() {
                    ui.add_space(10.0);
                    self.ui_adb_missing_actions(ui);
                }
            });
    }

    pub(super) fn ui_adb_missing_actions(&mut self, ui: &mut egui::Ui) {
        Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(t(
                        self.lang,
                        "ADB belum ditemukan otomatis",
                        "ADB not found automatically",
                    ))
                    .strong()
                    .size(13.0)
                    .color(TEXT_PRI),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(t(
                        self.lang,
                        "Rakit sudah mencari di PATH, ANDROID_HOME/ANDROID_SDK_ROOT, dan folder SDK umum. Unduh Platform-Tools lalu ekstrak, atau pilih file adb secara manual.",
                        "Rakit searched PATH, ANDROID_HOME/ANDROID_SDK_ROOT, and common SDK folders. Download Platform-Tools and extract it, or select the adb binary manually.",
                    ))
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(t(
                            self.lang,
                            "Unduh Platform-Tools (ZIP)",
                            "Download Platform-Tools (ZIP)",
                        ))
                        .clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(
                            adb::platform_tools_download_url(),
                        ));
                    }
                    let pick_label = if cfg!(windows) {
                        t(self.lang, "Pilih adb.exe...", "Select adb.exe...")
                    } else {
                        t(self.lang, "Pilih adb...", "Select adb...")
                    };
                    if ui.button(pick_label).clicked() {
                        let mut dialog = rfd::FileDialog::new();
                        if cfg!(windows) {
                            dialog = dialog.add_filter("ADB Executable", &["exe"]);
                        }
                        if let Some(file) = dialog.pick_file() {
                            self.custom_adb_path = Some(file);
                            self.devices_error = None;
                            self.save_config();
                            self.refresh_doctor();
                            self.refresh_devices();
                        }
                    }
                    if ui.button(t(self.lang, "Cari Ulang", "Re-scan")).clicked() {
                        self.refresh_doctor();
                        self.refresh_devices();
                    }
                });
                ui.add_space(6.0);
                ui.hyperlink_to(
                    RichText::new(t(
                        self.lang,
                        "Buka halaman resmi Android SDK Platform-Tools",
                        "Open official Android SDK Platform-Tools page",
                    ))
                    .size(12.0),
                    adb::PLATFORM_TOOLS_PAGE_URL,
                );
            });
    }
}
