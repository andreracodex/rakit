use std::path::PathBuf;
use std::thread;

use eframe::egui::{self, Color32, FontId, Frame, Margin, RichText, Rounding, Stroke, TextEdit};

use crate::adb;
use crate::device::select_device;
use crate::reverse;

use super::{
    banner, draw_device_icon, draw_status_dot, t, BgMsg, RakitApp, AMBER, AMBER_BG, AMBER_BORDER,
    BG_PANEL, BORDER, GREEN, RED, RED_BG, RED_BORDER, TEXT_MUTED, TEXT_PRI,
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

        egui::ScrollArea::vertical()
            .id_salt("install_main_scroll")
            .show(ui, |ui| {

        match select_device(&self.devices, self.selected_serial.as_deref(), "install <file.apk>") {
            Ok(dev) => {
                let kind = dev.form_factor();
                let device_name = self
                    .device_details
                    .as_ref()
                    .filter(|d| d.serial == dev.serial)
                    .map(|d| format!("{} {}", d.manufacturer, d.model).trim().to_string())
                    .filter(|s| !s.is_empty())
                    .or_else(|| dev.model.clone())
                    .unwrap_or_else(|| "-".to_string());

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Target:").color(TEXT_MUTED));
                    draw_status_dot(ui, GREEN);
                    draw_device_icon(ui, kind, GREEN);
                    ui.label(RichText::new(&dev.serial).monospace().color(TEXT_PRI));
                    ui.label(RichText::new(format!("·  {}", device_name)).color(TEXT_PRI));
                    ui.label(
                        RichText::new(format!("[{}]", kind.label()))
                            .monospace()
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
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
            let contents_lbl = if self.apk_contents_loading {
                t(self.lang, "Membaca ZIP...", "Reading ZIP...")
            } else {
                t(self.lang, "Isi APK", "APK Contents")
            };
            if ui
                .add_enabled(!self.apk_contents_loading, egui::Button::new(contents_lbl))
                .clicked()
            {
                self.start_inspect_apk_contents();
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

        ui.add_space(12.0);
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Reverse / Decompile APK")
                        .strong()
                        .size(12.5)
                        .color(TEXT_PRI),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(t(self.lang, "Dari App Hape:", "From Device App:"))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    let mut need_refresh_apps = false;
                    let selected_lbl = if self.reverse_selected_app.is_empty() {
                        t(self.lang, "Pilih App...", "Pick App...").to_string()
                    } else {
                        self.reverse_selected_app.clone()
                    };
                    egui::ComboBox::from_id_salt("reverse_app_picker")
                        .selected_text(RichText::new(selected_lbl).monospace().size(11.5))
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            if self.apps.is_empty() {
                                let msg = if self.apps_loading {
                                    t(self.lang, "Memuat daftar aplikasi...", "Loading apps...")
                                } else {
                                    t(self.lang, "Muat daftar aplikasi", "Load installed apps")
                                };
                                if ui.selectable_label(false, msg).clicked() && !self.apps_loading {
                                    need_refresh_apps = true;
                                }
                            } else {
                                ui.add(
                                    TextEdit::singleline(&mut self.reverse_app_filter)
                                        .hint_text(t(
                                            self.lang,
                                            "Ketik untuk filter...",
                                            "Type to filter...",
                                        ))
                                        .font(FontId::monospace(11.5))
                                        .desired_width(210.0),
                                );
                                ui.separator();
                                let filter = self.reverse_app_filter.trim().to_ascii_lowercase();
                                let mut any = false;
                                for pkg in &self.apps {
                                    if !filter.is_empty()
                                        && !pkg.to_ascii_lowercase().contains(&filter)
                                    {
                                        continue;
                                    }
                                    any = true;
                                    let active = self.reverse_selected_app == *pkg;
                                    if ui
                                        .selectable_label(
                                            active,
                                            RichText::new(pkg).monospace().size(11.5),
                                        )
                                        .clicked()
                                    {
                                        self.reverse_selected_app = pkg.clone();
                                    }
                                }
                                if !any {
                                    ui.label(
                                        RichText::new(t(
                                            self.lang,
                                            "Tidak ada yang cocok.",
                                            "No matching apps.",
                                        ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                    );
                                }
                                ui.separator();
                                if ui
                                    .selectable_label(
                                        false,
                                        RichText::new(t(
                                            self.lang,
                                            "Muat ulang daftar",
                                            "Refresh list",
                                        ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                    )
                                    .clicked()
                                {
                                    need_refresh_apps = true;
                                }
                            }
                        });
                    if need_refresh_apps {
                        self.refresh_apps();
                    }

                    let can_pull = !self.reverse_busy && !self.reverse_selected_app.is_empty();
                    let pull_lbl = if self.reverse_busy {
                        t(self.lang, "Mengambil...", "Pulling...")
                    } else {
                        t(self.lang, "Ambil & Muat APK", "Pull & Load APK")
                    };
                    if ui.add_enabled(can_pull, egui::Button::new(pull_lbl)).clicked() {
                        self.pull_selected_app_for_reverse();
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !self.reverse_busy,
                            egui::Button::new(t(
                                self.lang,
                                "Ekstrak Isi APK (ZIP)...",
                                "Extract APK Contents (ZIP)...",
                            )),
                        )
                        .clicked()
                    {
                        self.run_extract_apk_zip();
                    }

                    ui.add_enabled(
                        !self.reverse_busy && self.jadx_gui_path.is_some(),
                        egui::Button::new(t(self.lang, "Buka di JADX-GUI", "Open in JADX-GUI")),
                    )
                    .on_disabled_hover_text(t(
                        self.lang,
                        "Pasang jadx-gui di PATH untuk membuka GUI decompiler",
                        "Install jadx-gui in PATH to open the GUI decompiler",
                    ))
                    .clicked()
                    .then(|| self.run_jadx_gui());

                    ui.add_enabled(
                        !self.reverse_busy && self.jadx_cli_path.is_some(),
                        egui::Button::new(t(self.lang, "Decompile (jadx)", "Decompile (jadx)")),
                    )
                    .on_disabled_hover_text(t(
                        self.lang,
                        "Pasang jadx di PATH untuk decompile ke Java",
                        "Install jadx in PATH to decompile to Java",
                    ))
                    .clicked()
                    .then(|| self.run_decompile(false));

                    ui.add_enabled(
                        !self.reverse_busy && self.apktool_path.is_some(),
                        egui::Button::new(t(self.lang, "Decompile (apktool)", "Decompile (apktool)")),
                    )
                    .on_disabled_hover_text(t(
                        self.lang,
                        "Pasang apktool di PATH untuk decompile ke Smali/Resources",
                        "Install apktool in PATH to decompile to Smali/Resources",
                    ))
                    .clicked()
                    .then(|| self.run_decompile(true));
                });

                if self.jadx_gui_path.is_none()
                    && self.jadx_cli_path.is_none()
                    && self.apktool_path.is_none()
                {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(t(
                                self.lang,
                                "Tombol JADX / Apktool nonaktif karena belum terpasang di PATH:",
                                "JADX / Apktool buttons are disabled because they are not installed in PATH:",
                            ))
                            .size(11.5)
                            .color(AMBER),
                        );
                        ui.hyperlink_to(
                            RichText::new("Download JADX").size(11.5),
                            "https://github.com/skylot/jadx/releases",
                        );
                        ui.hyperlink_to(
                            RichText::new("Download Apktool").size(11.5),
                            "https://apktool.org/",
                        );
                    });
                }

                if let Some(res) = &self.reverse_result {
                    ui.add_space(8.0);
                    match res {
                        Ok(msg) => banner(
                            ui,
                            Color32::from_rgb(15, 28, 20),
                            Color32::from_rgb(42, 95, 56),
                            GREEN,
                            "[reverse]",
                            msg,
                        ),
                        Err(err) => banner(ui, RED_BG, RED_BORDER, RED, "[reverse]", err),
                    }
                }
            });

        if let Some(contents_res) = &self.apk_contents {
            ui.add_space(12.0);
            match contents_res {
                Ok(summary) => {
                    Frame::none()
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({} files)   |   DEX: {}   |   ABI: {}",
                                        t(self.lang, "Isi APK", "APK Contents"),
                                        summary.total_entries,
                                        if summary.dex_files.is_empty() {
                                            "-".to_string()
                                        } else {
                                            summary.dex_files.join(", ")
                                        },
                                        if summary.native_abis.is_empty() {
                                            "-".to_string()
                                        } else {
                                            summary.native_abis.join(", ")
                                        },
                                    ))
                                    .monospace()
                                    .size(12.0)
                                    .color(TEXT_PRI),
                                );
                            });
                            ui.add_space(6.0);
                            ui.add(
                                TextEdit::singleline(&mut self.apk_contents_filter)
                                    .hint_text(t(
                                        self.lang,
                                        "Filter isi APK (contoh: .so, .dex, assets/)...",
                                        "Filter APK entries (e.g. .so, .dex, assets/)...",
                                    ))
                                    .font(FontId::monospace(11.5))
                                    .desired_width(280.0),
                            );
                            ui.add_space(6.0);
                            let q = self.apk_contents_filter.trim().to_ascii_lowercase();
                            egui::ScrollArea::vertical()
                                .id_salt("apk_zip_entries_scroll")
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for entry in summary.entries.iter().filter(|e| {
                                        q.is_empty() || e.name.to_ascii_lowercase().contains(&q)
                                    }) {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:<55}  ({} B)",
                                                entry.name, entry.uncompressed_size
                                            ))
                                            .monospace()
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                        );
                                    }
                                });
                        });
                }
                Err(err) => banner(ui, RED_BG, RED_BORDER, RED, "[zip]", err),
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
            });
    }

    pub(super) fn start_inspect_apk_contents(&mut self) {
        let apk = PathBuf::from(self.apk_path.trim());
        if !apk.is_file() {
            self.apk_contents = Some(Err(format!(
                "Berkas APK tidak ditemukan: {}",
                apk.display()
            )));
            return;
        }
        self.apk_contents_loading = true;
        self.apk_contents = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = reverse::inspect_apk_contents(&apk).map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ApkContentsDone(res));
            ctx.request_repaint();
        });
    }

    fn run_jadx_gui(&mut self) {
        let apk = PathBuf::from(self.apk_path.trim());
        if !apk.is_file() {
            self.reverse_result = Some(Err(format!(
                "Berkas APK tidak ditemukan: {}",
                apk.display()
            )));
            return;
        }
        let Some(jadx_gui) = self.jadx_gui_path.clone() else {
            return;
        };
        match reverse::launch_jadx_gui(&jadx_gui, &apk) {
            Ok(()) => {
                self.reverse_result = Some(Ok(format!("JADX-GUI dibuka untuk {}", apk.display())));
            }
            Err(e) => self.reverse_result = Some(Err(e.to_string())),
        }
    }

    fn run_decompile(&mut self, use_apktool: bool) {
        let apk = PathBuf::from(self.apk_path.trim());
        if !apk.is_file() {
            self.reverse_result = Some(Err(format!(
                "Berkas APK tidak ditemukan: {}",
                apk.display()
            )));
            return;
        }
        let Some(out_dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let tool_path = if use_apktool {
            self.apktool_path.clone()
        } else {
            self.jadx_cli_path.clone()
        };
        let Some(tool) = tool_path else {
            return;
        };
        self.reverse_busy = true;
        self.reverse_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = if use_apktool {
                reverse::decompile_with_apktool(&tool, &apk, &out_dir)
            } else {
                reverse::decompile_with_jadx(&tool, &apk, &out_dir)
            }
            .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ReverseActionDone(res));
            ctx.request_repaint();
        });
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

    fn pull_selected_app_for_reverse(&mut self) {
        let app_id = self.reverse_selected_app.trim().to_string();
        if app_id.is_empty() {
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), "extract") {
            Ok(d) => d.clone(),
            Err(e) => {
                self.reverse_result = Some(Err(e.to_string()));
                return;
            }
        };
        let dest_dir = std::env::temp_dir().join("rakit_apks");
        let _ = std::fs::create_dir_all(&dest_dir);
        let dest = dest_dir.join(format!("{}.apk", app_id));

        self.reverse_busy = true;
        self.reverse_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| {
                    adb::extract_app_apk(&p, &dev.serial, &app_id, &dest)?;
                    Ok(dest)
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::PulledForReverse(res));
            ctx.request_repaint();
        });
    }

    fn run_extract_apk_zip(&mut self) {
        let apk = PathBuf::from(self.apk_path.trim());
        if !apk.is_file() {
            self.reverse_result = Some(Err(format!(
                "Berkas APK tidak ditemukan: {}",
                apk.display()
            )));
            return;
        }
        let Some(out_dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.reverse_busy = true;
        self.reverse_result = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = reverse::extract_apk_to_dir(&apk, &out_dir).map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ReverseActionDone(res));
            ctx.request_repaint();
        });
    }
}
