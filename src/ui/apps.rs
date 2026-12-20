use std::path::PathBuf;
use std::thread;

use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, TextEdit};

use crate::adb;
use crate::device::select_device;

use super::{
    banner, t, AppAction, BgMsg, RakitApp, Tab, AMBER, AMBER_BG, AMBER_BORDER, BG_CARD, BG_PANEL,
    BORDER, GREEN, RED, RED_BG, RED_BORDER, TEXT_MUTED, TEXT_PRI,
};

impl RakitApp {
    pub(super) fn refresh_apps(&mut self) {
        if self.apps_loading {
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "apps") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.apps_error = Some(e.to_string());
                return;
            }
        };
        self.apps_loading = true;
        self.apps_error = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        let third_party_only = self.apps_third_party_only;
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::list_packages(&p, &dev.serial, third_party_only))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::AppsDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_app_action(&mut self, action: AppAction, app_id: String) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "apps") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.apps_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.apps_action_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let mut should_refresh = false;
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|adb| match action {
                    AppAction::Launch => {
                        adb::launch_app(&adb, &dev.serial, &app_id)?;
                        Ok(format!("Aplikasi '{}' dibuka di {}.", app_id, dev.serial))
                    }
                    AppAction::ForceStop => {
                        adb::force_stop_app(&adb, &dev.serial, &app_id)?;
                        Ok(format!("Aplikasi '{}' dihentikan di {}.", app_id, dev.serial))
                    }
                    AppAction::ClearData => {
                        adb::clear_app_data(&adb, &dev.serial, &app_id)?;
                        Ok(format!("Data '{}' dihapus di {}.", app_id, dev.serial))
                    }
                    AppAction::Uninstall => {
                        let out = adb::uninstall_app(&adb, &dev.serial, &app_id)?;
                        should_refresh = true;
                        Ok(format!("Aplikasi '{}' dihapus ({}).", app_id, out))
                    }
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::AppActionDone(res, should_refresh));
            ctx.request_repaint();
        });
    }

    pub(super) fn ui_apps(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(self.lang, "Aplikasi Terpasang", "Installed Apps"))
                        .strong()
                        .size(17.0)
                        .color(TEXT_PRI),
                );
                ui.label(
                    RichText::new("adb -s <SERIAL> shell pm list packages")
                        .monospace()
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let btn_lbl = if self.apps_loading {
                    t(self.lang, "Memuat...", "Loading...")
                } else {
                    t(self.lang, "Muat ulang", "Refresh")
                };
                if ui.add_enabled(!self.apps_loading, egui::Button::new(btn_lbl)).clicked() {
                    self.refresh_apps();
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        if let Err(e) = select_device(&self.devices, self.selected_serial.as_deref(), "apps") {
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

        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.apps_filter)
                    .hint_text(t(
                        self.lang,
                        "Cari package (contoh: com.example)...",
                        "Search package (e.g. com.example)...",
                    ))
                    .font(FontId::monospace(12.5))
                    .desired_width(280.0),
            );
            if ui
                .checkbox(
                    &mut self.apps_third_party_only,
                    t(self.lang, "Hanya aplikasi pengguna (-3)", "User apps only (-3)"),
                )
                .changed()
            {
                self.refresh_apps();
            }
        });

        if let Some(err) = &self.apps_error {
            ui.add_space(8.0);
            banner(ui, RED_BG, RED_BORDER, RED, "[error]", err);
        }
        if let Some(res) = &self.apps_action_result {
            ui.add_space(8.0);
            match res {
                Ok(msg) => banner(
                    ui,
                    Color32::from_rgb(15, 28, 20),
                    Color32::from_rgb(42, 95, 56),
                    GREEN,
                    "[aksi]",
                    msg,
                ),
                Err(err) => banner(ui, RED_BG, RED_BORDER, RED, "[gagal]", err),
            }
        }

        ui.add_space(10.0);
        let q = self.apps_filter.trim().to_ascii_lowercase();
        let filtered: Vec<String> = self
            .apps
            .iter()
            .filter(|p| q.is_empty() || p.to_ascii_lowercase().contains(&q))
            .cloned()
            .collect();

        let mut start_logcat_pkg: Option<String> = None;
        let mut extract_apk_pkg: Option<String> = None;
        let mut inspect_pkg: Option<String> = None;
        let mut pending_action: Option<(AppAction, String)> = None;

        let list_max_h = if self.selected_pkg_info.is_some() {
            (ui.available_height() * 0.45).max(150.0)
        } else {
            ui.available_height().max(200.0)
        };

        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                let avail = ui.available_size();
                egui::ScrollArea::vertical()
                    .max_height(list_max_h)
                    .show(ui, |ui| {
                        ui.set_min_width(avail.x);
                        if filtered.is_empty() {
                            let msg = if self.apps_loading {
                                t(self.lang, "Memuat daftar paket...", "Loading package list...")
                            } else if self.apps.is_empty() {
                                t(
                                    self.lang,
                                    "Belum ada daftar aplikasi. Klik 'Muat ulang'.",
                                    "No apps loaded yet. Click 'Refresh'.",
                                )
                            } else {
                                t(
                                    self.lang,
                                    "Tidak ada package yang cocok dengan filter.",
                                    "No packages match the filter.",
                                )
                            };
                            ui.label(RichText::new(msg).monospace().size(12.0).color(TEXT_MUTED));
                        } else {
                            for (idx, pkg) in filtered.iter().enumerate() {
                                if idx > 0 {
                                    ui.separator();
                                }
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(pkg).monospace().size(12.5).color(TEXT_PRI),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let is_confirming =
                                            self.confirm_uninstall.as_deref() == Some(pkg.as_str());
                                        if is_confirming {
                                            if ui.button(t(self.lang, "Batal", "Cancel")).clicked() {
                                                self.confirm_uninstall = None;
                                            }
                                            if ui
                                                .button(
                                                    RichText::new(t(
                                                        self.lang,
                                                        "Yakin Hapus?",
                                                        "Confirm?",
                                                    ))
                                                    .color(RED),
                                                )
                                                .clicked()
                                            {
                                                pending_action =
                                                    Some((AppAction::Uninstall, pkg.clone()));
                                                self.confirm_uninstall = None;
                                            }
                                        } else {
                                            if ui.button(t(self.lang, "Hapus", "Uninstall")).clicked() {
                                                self.confirm_uninstall = Some(pkg.clone());
                                            }
                                            if ui.button(t(self.lang, "Hapus Data", "Clear")).clicked() {
                                                pending_action =
                                                    Some((AppAction::ClearData, pkg.clone()));
                                            }
                                            if ui.button(t(self.lang, "Hentikan", "Stop")).clicked() {
                                                pending_action =
                                                    Some((AppAction::ForceStop, pkg.clone()));
                                            }
                                            if ui.button(t(self.lang, "Buka", "Launch")).clicked() {
                                                pending_action =
                                                    Some((AppAction::Launch, pkg.clone()));
                                            }
                                            if ui
                                                .button(t(self.lang, "Ekstrak APK", "Extract APK"))
                                                .clicked()
                                            {
                                                extract_apk_pkg = Some(pkg.clone());
                                            }
                                            if ui.button("Logcat").clicked() {
                                                start_logcat_pkg = Some(pkg.clone());
                                            }
                                            if ui.button("Info").clicked() {
                                                inspect_pkg = Some(pkg.clone());
                                            }
                                        }
                                    });
                                });
                            }
                        }
                    });
            });

        if let Some(pkg) = start_logcat_pkg {
            self.app_id = pkg;
            self.log_all_processes = false;
            self.tab = Tab::Logcat;
            self.start_logs();
        }
        if let Some(pkg) = extract_apk_pkg {
            if let Some(dest) = rfd::FileDialog::new()
                .add_filter("Android APK", &["apk"])
                .set_file_name(format!("{}.apk", pkg))
                .save_file()
            {
                self.run_extract_apk(pkg, dest);
            }
        }
        if let Some(pkg) = inspect_pkg {
            self.fetch_package_info(pkg);
        }
        if let Some((act, pkg)) = pending_action {
            self.run_app_action(act, pkg);
        }

        if let Some(info) = self.selected_pkg_info.clone() {
            ui.add_space(12.0);
            let mut perm_toggle: Option<(String, bool)> = None;
            let mut close_info = false;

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
                                "{} — {}",
                                t(self.lang, "Detail Paket", "Package Info"),
                                info.package_name
                            ))
                            .strong()
                            .size(13.5)
                            .color(TEXT_PRI),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button(t(self.lang, "Tutup", "Close")).clicked() {
                                close_info = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "versionName: {}   |   versionCode: {}   |   targetSdk: {}",
                                if info.version_name.is_empty() { "-" } else { &info.version_name },
                                if info.version_code.is_empty() { "-" } else { &info.version_code },
                                if info.target_sdk.is_empty() { "-" } else { &info.target_sdk },
                            ))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            t(self.lang, "Izin Runtime", "Runtime Permissions"),
                            info.permissions.len()
                        ))
                        .size(12.5)
                        .color(TEXT_PRI),
                    );
                    ui.add_space(4.0);

                    if info.permissions.is_empty() {
                        ui.label(
                            RichText::new(t(
                                self.lang,
                                "Tidak ada izin runtime yang tercatat.",
                                "No runtime permissions recorded.",
                            ))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("pkg_perms_scroll")
                            .max_height(ui.available_height().max(120.0))
                            .show(ui, |ui| {
                                for perm in &info.permissions {
                                    Frame::none()
                                        .fill(BG_CARD)
                                        .rounding(Rounding::same(4.0))
                                        .inner_margin(Margin::symmetric(8.0, 4.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let (dot_col, st_lbl) = if perm.granted {
                                                    (GREEN, "granted")
                                                } else {
                                                    (AMBER, "denied")
                                                };
                                                ui.label(RichText::new("●").size(8.5).color(dot_col));
                                                ui.label(
                                                    RichText::new(&perm.name)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(TEXT_PRI),
                                                );
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        let btn_lbl = if perm.granted {
                                                            t(self.lang, "Cabut", "Revoke")
                                                        } else {
                                                            t(self.lang, "Izinkan", "Grant")
                                                        };
                                                        if ui.small_button(btn_lbl).clicked() {
                                                            perm_toggle = Some((
                                                                perm.name.clone(),
                                                                !perm.granted,
                                                            ));
                                                        }
                                                        ui.label(
                                                            RichText::new(st_lbl)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(dot_col),
                                                        );
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(3.0);
                                }
                            });
                    }
                });

            if close_info {
                self.selected_pkg_info = None;
            } else if let Some((perm, grant)) = perm_toggle {
                self.toggle_permission(info.package_name, perm, grant);
            }
        }
    }

    pub(super) fn fetch_package_info(&mut self, app_id: String) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "dumpsys package") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.apps_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.pkg_info_loading = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::fetch_package_info(&p, &dev.serial, &app_id))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::PackageInfoDone(res));
            ctx.request_repaint();
        });
    }

    fn toggle_permission(&mut self, app_id: String, perm: String, grant: bool) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "pm grant") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.apps_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::set_app_permission(&p, &dev.serial, &app_id, &perm, grant))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::PermissionUpdated(app_id, res));
            ctx.request_repaint();
        });
    }

    fn run_extract_apk(&mut self, app_id: String, dest: PathBuf) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "extract") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.apps_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.apps_action_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|adb| {
                    adb::extract_app_apk(&adb, &dev.serial, &app_id, &dest)?;
                    Ok(format!(
                        "APK '{}' diekstrak ke {}.",
                        app_id,
                        dest.display()
                    ))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::AppActionDone(res, false));
            ctx.request_repaint();
        });
    }
}
