use std::path::PathBuf;
use std::thread;

use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, TextEdit,
};

use crate::adb;
use crate::device::select_device;

use super::{
    banner, t, BgMsg, RakitApp, AMBER, AMBER_BG, AMBER_BORDER, BG_PANEL, BLUE, BORDER, GREEN, RED,
    RED_BG, RED_BORDER, TEXT_MUTED, TEXT_PRI,
};

impl RakitApp {
    pub(super) fn refresh_files(&mut self) {
        if self.files_loading {
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "shell ls") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.files_error = Some(e.to_string());
                return;
            }
        };
        let dir = normalize_remote_dir(&self.files_path);
        self.files_path = dir.clone();
        self.files_loading = true;
        self.files_error = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::list_remote_files(&p, &dev.serial, &dir))
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::FilesDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn run_push_file(&mut self, local_path: PathBuf) {
        if adb::parse_run_as_path(&self.files_path).is_some() {
            self.files_action_result = Some(Err(t(
                self.lang,
                "Unggah langsung ke direktori run-as belum didukung; gunakan /sdcard.",
                "Direct upload to run-as directories is not supported; use /sdcard.",
            )
            .to_string()));
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "push") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.files_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        let remote_dir = normalize_remote_dir(&self.files_path);
        let file_name = local_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "upload".to_string());
        let remote_dest = join_remote_path(&remote_dir, &file_name);

        self.files_busy = true;
        self.files_action_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::push_file(&p, &dev.serial, &local_path, &remote_dest)?;
                    Ok(format!("{} → {}", local_path.display(), remote_dest))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::FileActionDone(res, true));
            ctx.request_repaint();
        });
    }

    fn run_pull_file(&mut self, remote_path: String, local_dest: PathBuf) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "pull") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.files_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.files_busy = true;
        self.files_action_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::pull_file(&p, &dev.serial, &remote_path, &local_dest)?;
                    Ok(format!("{} → {}", remote_path, local_dest.display()))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::FileActionDone(res, false));
            ctx.request_repaint();
        });
    }

    fn run_delete_remote(&mut self, remote_path: String, is_dir: bool) {
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "shell rm") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.files_action_result = Some(Err(e.to_string()));
                return;
            }
        };
        self.files_busy = true;
        self.files_action_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::remove_remote_path(&p, &dev.serial, &remote_path, is_dir)?;
                    Ok(format!("Dihapus: {}", remote_path))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::FileActionDone(res, true));
            ctx.request_repaint();
        });
    }

    pub(super) fn ui_files(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(self.lang, "Berkas Perangkat", "Device Files"))
                        .strong()
                        .size(17.0)
                        .color(TEXT_PRI),
                );
                ui.label(
                    RichText::new("adb -s <SERIAL> shell ls -la / push / pull")
                        .monospace()
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let refresh_lbl = if self.files_loading {
                    t(self.lang, "Memuat...", "Loading...")
                } else {
                    t(self.lang, "Muat ulang", "Refresh")
                };
                if ui
                    .add_enabled(!self.files_loading, egui::Button::new(refresh_lbl))
                    .clicked()
                {
                    self.refresh_files();
                }
                if ui
                    .add_enabled(
                        !self.files_busy,
                        egui::Button::new(t(self.lang, "Unggah File...", "Upload File...")),
                    )
                    .clicked()
                {
                    if let Some(file) = rfd::FileDialog::new().pick_file() {
                        self.run_push_file(file);
                    }
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        if let Err(e) = select_device(&self.devices, self.selected_serial.as_deref(), "shell ls") {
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
            if ui.button(t(self.lang, "< Naik", "< Up")).clicked() {
                let parent = parent_remote_dir(&self.files_path);
                self.files_path = parent;
                self.refresh_files();
            }
            let resp = ui.add(
                TextEdit::singleline(&mut self.files_path)
                    .font(FontId::monospace(12.5))
                    .desired_width(300.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter || ui.button(t(self.lang, "Buka", "Go")).clicked() {
                self.refresh_files();
            }
            for preset in ["/sdcard", "/sdcard/Download", "/sdcard/Pictures"] {
                if ui.small_button(preset).clicked() {
                    self.files_path = preset.to_string();
                    self.refresh_files();
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("App Data (run-as):")
                    .monospace()
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
            ui.add(
                TextEdit::singleline(&mut self.app_id)
                    .hint_text("com.example.app")
                    .font(FontId::monospace(11.5))
                    .desired_width(185.0),
            );
            let pkg = self.app_id.trim().to_string();
            for (lbl, sub) in [("root", "."), ("shared_prefs", "shared_prefs"), ("databases", "databases")] {
                if ui.add_enabled(!pkg.is_empty(), egui::Button::new(lbl).small()).clicked() {
                    self.files_path = format!("run-as:{}:{}", pkg, sub);
                    self.refresh_files();
                }
            }
        });

        if let Some(err) = &self.files_error {
            ui.add_space(8.0);
            banner(ui, RED_BG, RED_BORDER, RED, "[error]", err);
        }
        if let Some(res) = &self.files_action_result {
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

        ui.add_space(10.0);
        let mut enter_dir: Option<String> = None;
        let mut download_file: Option<(String, String)> = None;
        let mut delete_target: Option<(String, bool)> = None;

        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                let avail = ui.available_size();
                egui::ScrollArea::vertical()
                    .max_height(avail.y.max(200.0))
                    .show(ui, |ui| {
                        ui.set_min_width(avail.x);
                        if self.files_entries.is_empty() {
                            let msg = if self.files_loading {
                                t(self.lang, "Memuat berkas...", "Loading files...")
                            } else {
                                t(self.lang, "Direktori kosong.", "Directory is empty.")
                            };
                            ui.label(RichText::new(msg).monospace().size(12.0).color(TEXT_MUTED));
                        } else {
                            for (idx, entry) in self.files_entries.iter().enumerate() {
                                if idx > 0 {
                                    ui.separator();
                                }
                                let full_path = join_remote_path(&self.files_path, &entry.name);
                                ui.horizontal(|ui| {
                                    let icon = if entry.is_dir { "[DIR]" } else { "[FILE]" };
                                    let col = if entry.is_dir { BLUE } else { TEXT_PRI };
                                    let lbl = RichText::new(format!("{} {}", icon, entry.name))
                                        .monospace()
                                        .size(12.5)
                                        .color(col);
                                    if entry.is_dir {
                                        if ui.selectable_label(false, lbl).clicked() {
                                            enter_dir = Some(full_path.clone());
                                        }
                                    } else {
                                        ui.label(lbl);
                                    }

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let is_confirming = self.confirm_delete_file.as_deref()
                                            == Some(full_path.as_str());
                                        if is_confirming {
                                            if ui.button(t(self.lang, "Batal", "Cancel")).clicked() {
                                                self.confirm_delete_file = None;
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
                                                delete_target = Some((full_path.clone(), entry.is_dir));
                                                self.confirm_delete_file = None;
                                            }
                                        } else {
                                            if ui
                                                .add_enabled(
                                                    !self.files_busy,
                                                    egui::Button::new(t(self.lang, "Hapus", "Delete")),
                                                )
                                                .clicked()
                                            {
                                                self.confirm_delete_file = Some(full_path.clone());
                                            }
                                            if !entry.is_dir
                                                && ui
                                                    .add_enabled(
                                                        !self.files_busy,
                                                        egui::Button::new(t(
                                                            self.lang,
                                                            "Unduh",
                                                            "Download",
                                                        )),
                                                    )
                                                    .clicked()
                                            {
                                                download_file =
                                                    Some((full_path.clone(), entry.name.clone()));
                                            }
                                            if !entry.is_dir {
                                                ui.label(
                                                    RichText::new(format!("{} B", entry.size))
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(TEXT_MUTED),
                                                );
                                            }
                                        }
                                    });
                                });
                            }
                        }
                    });
            });

        if let Some(dir) = enter_dir {
            self.files_path = dir;
            self.refresh_files();
        }
        if let Some((remote_path, file_name)) = download_file {
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name(&file_name)
                .save_file()
            {
                self.run_pull_file(remote_path, dest);
            }
        }
        if let Some((remote_path, is_dir)) = delete_target {
            self.run_delete_remote(remote_path, is_dir);
        }
    }
}

fn normalize_remote_dir(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((pkg, sub)) = adb::parse_run_as_path(trimmed) {
        let clean_sub = sub.trim_end_matches('/');
        let s = if clean_sub.is_empty() { "." } else { clean_sub };
        return format!("run-as:{}:{}", pkg, s);
    }
    if trimmed.is_empty() {
        "/sdcard".to_string()
    } else if trimmed.len() > 1 && trimmed.ends_with('/') {
        trimmed.trim_end_matches('/').to_string()
    } else {
        trimmed.to_string()
    }
}

fn join_remote_path(dir: &str, name: &str) -> String {
    if let Some((pkg, sub)) = adb::parse_run_as_path(dir) {
        if sub == "." {
            return format!("run-as:{}:{}", pkg, name);
        }
        return format!("run-as:{}:{}/{}", pkg, sub.trim_end_matches('/'), name);
    }
    let base = normalize_remote_dir(dir);
    if base == "/" {
        format!("/{}", name)
    } else {
        format!("{}/{}", base, name)
    }
}

fn parent_remote_dir(dir: &str) -> String {
    if let Some((pkg, sub)) = adb::parse_run_as_path(dir) {
        if sub == "." || !sub.contains('/') {
            return format!("run-as:{}:.", pkg);
        }
        let parent = sub.rsplit_once('/').map(|(p, _)| p).unwrap_or(".");
        return format!("run-as:{}:{}", pkg, parent);
    }
    let norm = normalize_remote_dir(dir);
    if norm == "/" {
        return "/".to_string();
    }
    match norm.rsplit_once('/') {
        Some(("", _)) | None => "/".to_string(),
        Some((parent, _)) => parent.to_string(),
    }
}
