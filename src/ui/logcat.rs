use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use eframe::egui::{
    self, Align, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, TextEdit,
};

use crate::adb;
use crate::device::select_device;

use super::{
    banner, level_toggle, t, BgMsg, LogEntry, RakitApp, AMBER, AMBER_BG, AMBER_BORDER, BG_PANEL,
    BLUE, BORDER, CRASH_BG, GREEN, RED, RED_BG, RED_BORDER, TEXT_MUTED, TEXT_PRI,
};
#[cfg(windows)]
use super::CREATE_NO_WINDOW;

impl RakitApp {
    fn launch_selected_app(&mut self) {
        let app_id = self.app_id.trim().to_string();
        if app_id.is_empty() {
            self.log_error = Some(
                t(
                    self.lang,
                    "Pilih atau masukkan App ID terlebih dahulu.",
                    "Select or enter an App ID first.",
                )
                .to_string(),
            );
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), &format!("launch {}", app_id)) {
            Ok(d) => d.clone(),
            Err(e) => {
                self.log_error = Some(e.to_string());
                return;
            }
        };
        let adb_path = match adb::find_adb(self.custom_adb_path.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                self.log_error = Some(e.to_string());
                return;
            }
        };
        self.log_error = None;
        self.log_status = Some(format!("Membuka '{}' di {}...", app_id, dev.serial));
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            match adb::launch_app(&adb_path, &dev.serial, &app_id) {
                Ok(()) => {
                    let _ = tx.send(BgMsg::LogStatus(
                        None,
                        format!("Aplikasi '{}' dibuka di {}.", app_id, dev.serial),
                    ));
                }
                Err(e) => {
                    let _ = tx.send(BgMsg::LogStopped(Some(e.to_string())));
                }
            }
            ctx.request_repaint();
        });
    }

    pub(super) fn start_logs(&mut self) {
        self.stop_logs();
        let all_processes = self.log_all_processes;
        let app_id = self.app_id.trim().to_string();
        if !all_processes && app_id.is_empty() {
            self.log_error = Some(
                t(
                    self.lang,
                    "Masukkan application-id terlebih dahulu (contoh: com.example.app), atau aktifkan mode All-Process.",
                    "Enter an application-id first (e.g. com.example.app), or enable All-Process mode.",
                )
                .to_string(),
            );
            return;
        }
        let example = if all_processes {
            "logs".to_string()
        } else {
            format!("logs {}", app_id)
        };
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), &example) {
            Ok(d) => d.clone(),
            Err(e) => {
                self.log_error = Some(e.to_string());
                return;
            }
        };

        self.log_running = true;
        self.log_error = None;
        self.log_pid = None;
        self.log_status = Some(if all_processes {
            format!("Menghubungkan logcat (semua proses) di {}...", dev.serial)
        } else {
            format!("Memeriksa {} di {}...", app_id, dev.serial)
        });
        self.log_stop_flag.store(false, Ordering::SeqCst);
        self.save_config();

        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let serial = dev.serial;
        let child_slot = Arc::clone(&self.log_child);
        let stop_flag = Arc::clone(&self.log_stop_flag);
        let auto_reconnect = self.log_auto_reconnect;

        let adb_path = match adb::find_adb(self.custom_adb_path.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                self.log_running = false;
                self.log_error = Some(e.to_string());
                return;
            }
        };

        thread::spawn(move || {
            if all_processes {
                let _ = tx.send(BgMsg::LogStatus(
                    None,
                    format!("Mengalirkan semua proses (threadtime) dari {}", serial),
                ));
                ctx.request_repaint();

                let mut cmd = Command::new(&adb_path);
                cmd.args(["-s", &serial, "logcat", "-v", "threadtime"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                match cmd.spawn() {
                    Ok(mut child) => {
                        let stdout = child.stdout.take();
                        if let Ok(mut guard) = child_slot.lock() {
                            *guard = Some(child);
                        }
                        if let Some(stdout) = stdout {
                            let reader = BufReader::new(stdout);
                            for line in reader.lines().map_while(Result::ok) {
                                if stop_flag.load(Ordering::SeqCst) {
                                    break;
                                }
                                let level = adb::parse_log_level(&line);
                                let is_crash = adb::is_crash_line(&line);
                                if tx
                                    .send(BgMsg::LogLine(LogEntry {
                                        text: line,
                                        level,
                                        is_crash,
                                    }))
                                    .is_err()
                                {
                                    stop_flag.store(true, Ordering::SeqCst);
                                    break;
                                }
                                ctx.request_repaint();
                            }
                        }
                        if let Ok(mut guard) = child_slot.lock() {
                            if let Some(mut c) = guard.take() {
                                let _ = c.wait();
                            }
                        }
                        let _ = tx.send(BgMsg::LogStopped(None));
                    }
                    Err(e) => {
                        let _ = tx.send(BgMsg::LogStopped(Some(format!(
                            "Gagal menjalankan adb logcat: {}",
                            e
                        ))));
                    }
                }
                ctx.request_repaint();
                return;
            }

            if let Err(e) = adb::check_logcat_pid_support(&adb_path, &serial) {
                let _ = tx.send(BgMsg::LogStopped(Some(e.to_string())));
                ctx.request_repaint();
                return;
            }

            let mut first_attempt = true;
            loop {
                if stop_flag.load(Ordering::SeqCst) {
                    let _ = tx.send(BgMsg::LogStopped(None));
                    break;
                }

                let pid = match adb::find_main_pid(&adb_path, &serial, &app_id) {
                    Ok(pid) => pid,
                    Err(e) => {
                        if first_attempt || !auto_reconnect {
                            let _ = tx.send(BgMsg::LogStopped(Some(e.to_string())));
                            break;
                        }
                        let _ = tx.send(BgMsg::LogStatus(
                            None,
                            format!("Menunggu '{}' dimulai ulang di {}...", app_id, serial),
                        ));
                        ctx.request_repaint();
                        thread::sleep(Duration::from_millis(900));
                        continue;
                    }
                };

                if !first_attempt {
                    let _ = tx.send(BgMsg::LogLine(LogEntry {
                        text: format!(
                            "--- [rakit] Proses '{}' dimulai ulang (PID baru: {}) ---",
                            app_id, pid
                        ),
                        level: None,
                        is_crash: false,
                    }));
                }
                first_attempt = false;

                let _ = tx.send(BgMsg::LogStatus(
                    Some(pid),
                    format!("Mengalirkan '{}' (PID {}) dari {}", app_id, pid, serial),
                ));
                ctx.request_repaint();

                let mut cmd = Command::new(&adb_path);
                cmd.args(["-s", &serial, "logcat", "-v", "threadtime", &format!("--pid={}", pid)])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                match cmd.spawn() {
                    Ok(mut child) => {
                        let stdout = child.stdout.take();
                        if let Ok(mut guard) = child_slot.lock() {
                            *guard = Some(child);
                        }
                        if let Some(stdout) = stdout {
                            let reader = BufReader::new(stdout);
                            for line in reader.lines().map_while(Result::ok) {
                                if stop_flag.load(Ordering::SeqCst) {
                                    break;
                                }
                                let level = adb::parse_log_level(&line);
                                let is_crash = adb::is_crash_line(&line);
                                if tx
                                    .send(BgMsg::LogLine(LogEntry {
                                        text: line,
                                        level,
                                        is_crash,
                                    }))
                                    .is_err()
                                {
                                    stop_flag.store(true, Ordering::SeqCst);
                                    break;
                                }
                                ctx.request_repaint();
                            }
                        }
                        if let Ok(mut guard) = child_slot.lock() {
                            if let Some(mut c) = guard.take() {
                                let _ = c.wait();
                            }
                        }
                        if stop_flag.load(Ordering::SeqCst) || !auto_reconnect {
                            let _ = tx.send(BgMsg::LogStopped(None));
                            break;
                        }
                        thread::sleep(Duration::from_millis(700));
                    }
                    Err(e) => {
                        let _ = tx.send(BgMsg::LogStopped(Some(format!(
                            "Gagal menjalankan adb logcat: {}",
                            e
                        ))));
                        break;
                    }
                }
            }
            ctx.request_repaint();
        });
    }

    pub(super) fn stop_logs(&mut self) {
        self.log_stop_flag.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.log_child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        self.log_running = false;
    }

    pub(super) fn ui_logcat(&mut self, ui: &mut egui::Ui) {
        let compiled_regex = self.compile_log_regex();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Logcat").strong().size(17.0).color(TEXT_PRI));
                let sub = if self.log_all_processes {
                    "adb -s <SERIAL> logcat -v threadtime"
                } else {
                    "adb -s <SERIAL> logcat --pid=PID"
                };
                ui.label(RichText::new(sub).monospace().size(12.0).color(TEXT_MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(t(self.lang, "Bersihkan", "Clear")).clicked() {
                    self.log_lines.clear();
                }
                if ui.button(t(self.lang, "Simpan...", "Save...")).clicked() {
                    let filtered_text: String = self
                        .log_lines
                        .iter()
                        .filter(|e| self.log_matches_filter(e, compiled_regex.as_ref()))
                        .map(|e| e.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Text Log", &["txt", "log"])
                        .set_file_name("logcat.txt")
                        .save_file()
                    {
                        if let Err(e) = std::fs::write(&path, filtered_text) {
                            self.log_error = Some(format!("Gagal menyimpan log: {}", e));
                        }
                    }
                }
                let copied = self
                    .log_copied_until
                    .map(|t| t > Instant::now())
                    .unwrap_or(false);
                let copy_lbl = if copied {
                    t(self.lang, "Tersalin", "Copied")
                } else {
                    t(self.lang, "Salin", "Copy")
                };
                if ui.button(copy_lbl).clicked() {
                    let filtered_text: String = self
                        .log_lines
                        .iter()
                        .filter(|e| self.log_matches_filter(e, compiled_regex.as_ref()))
                        .map(|e| e.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx().copy_text(filtered_text);
                    self.log_copied_until = Some(Instant::now() + Duration::from_secs(2));
                }
                ui.checkbox(
                    &mut self.log_autoscroll,
                    t(self.lang, "Gulir Otomatis", "Auto-scroll"),
                );
                if !self.log_all_processes {
                    ui.checkbox(
                        &mut self.log_auto_reconnect,
                        t(self.lang, "PID Otomatis", "Auto-PID"),
                    );
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut self.log_all_processes,
                t(self.lang, "Semua Proses", "All-Process"),
            );
            if !self.log_all_processes {
                ui.label(RichText::new("App ID:").color(TEXT_MUTED));
                ui.add(
                    TextEdit::singleline(&mut self.app_id)
                        .hint_text("com.example.app")
                        .font(FontId::monospace(12.5))
                        .desired_width(200.0),
                );
                let mut picked_app: Option<String> = None;
                let mut need_refresh_apps = false;
                egui::ComboBox::from_id_salt("logcat_app_picker")
                    .selected_text(RichText::new(t(self.lang, "Pilih App", "Pick App")).size(12.0))
                    .width(210.0)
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
                                TextEdit::singleline(&mut self.log_app_filter)
                                    .hint_text(t(
                                        self.lang,
                                        "Ketik untuk filter...",
                                        "Type to filter...",
                                    ))
                                    .font(FontId::monospace(11.5))
                                    .desired_width(195.0),
                            );
                            ui.separator();
                            let filter = self.log_app_filter.trim().to_ascii_lowercase();
                            let mut any = false;
                            for pkg in &self.apps {
                                if !filter.is_empty() && !pkg.to_ascii_lowercase().contains(&filter) {
                                    continue;
                                }
                                any = true;
                                let active = self.app_id == *pkg;
                                if ui
                                    .selectable_label(active, RichText::new(pkg).monospace().size(11.5))
                                    .clicked()
                                {
                                    picked_app = Some(pkg.clone());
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
                                    RichText::new(t(self.lang, "Muat ulang daftar", "Refresh list"))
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
                if let Some(pkg) = picked_app {
                    self.app_id = pkg;
                }
            }
            if !self.log_all_processes
                && ui
                    .button(t(self.lang, "Buka App", "Launch App"))
                    .clicked()
            {
                self.launch_selected_app();
            }
            if self.log_running {
                if ui.button(t(self.lang, "Hentikan", "Stop")).clicked() {
                    self.stop_logs();
                }
            } else if ui.button(t(self.lang, "Mulai Logcat", "Start Logcat")).clicked() {
                self.start_logs();
            }

            ui.add_space(8.0);
            ui.add(
                TextEdit::singleline(&mut self.log_search)
                    .hint_text(if self.log_use_regex {
                        "Regex (contoh: FATAL|pid=\\d+)..."
                    } else {
                        t(self.lang, "Filter teks log...", "Filter log text...")
                    })
                    .font(FontId::monospace(12.0))
                    .desired_width(200.0),
            );
            ui.checkbox(&mut self.log_use_regex, "Regex");
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Level:").size(12.0).color(TEXT_MUTED));
            level_toggle(ui, "V", &mut self.log_show_v, TEXT_MUTED);
            level_toggle(ui, "D", &mut self.log_show_d, BLUE);
            level_toggle(ui, "I", &mut self.log_show_i, GREEN);
            level_toggle(ui, "W", &mut self.log_show_w, AMBER);
            level_toggle(ui, "E", &mut self.log_show_e, RED);
            ui.add_space(10.0);
            level_toggle(
                ui,
                t(self.lang, "Hanya Crash", "Crashes Only"),
                &mut self.log_crashes_only,
                RED,
            );
        });

        if let Some(regex_err) = &self.log_regex_error {
            ui.add_space(6.0);
            banner(ui, RED_BG, RED_BORDER, RED, "[regex]", regex_err);
        }
        if let Some(status) = &self.log_status {
            ui.add_space(6.0);
            ui.label(RichText::new(status).monospace().size(12.0).color(GREEN));
        }
        if let Some(err) = &self.log_error {
            ui.add_space(8.0);
            banner(ui, AMBER_BG, AMBER_BORDER, AMBER, "[logcat]", err);
        }

        ui.add_space(10.0);
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                let avail = ui.available_size();
                egui::ScrollArea::both()
                    .max_height(avail.y.max(180.0))
                    .stick_to_bottom(self.log_autoscroll)
                    .show(ui, |ui| {
                        ui.set_min_width(avail.x);
                        let mut shown = 0usize;
                        for entry in &self.log_lines {
                            if !self.log_matches_filter(entry, compiled_regex.as_ref()) {
                                continue;
                            }
                            shown += 1;
                            let col = if entry.is_crash {
                                RED
                            } else {
                                match entry.level {
                                    Some(adb::LogLevel::Error) | Some(adb::LogLevel::Fatal) => RED,
                                    Some(adb::LogLevel::Warn) => AMBER,
                                    Some(adb::LogLevel::Info) => GREEN,
                                    Some(adb::LogLevel::Debug) => BLUE,
                                    Some(adb::LogLevel::Verbose) => TEXT_MUTED,
                                    None => AMBER,
                                }
                            };
                            let mut rich = RichText::new(&entry.text).monospace().size(11.5).color(col);
                            if entry.is_crash {
                                rich = rich.strong().background_color(CRASH_BG);
                            }
                            ui.label(rich);
                        }
                        if shown == 0 {
                            let hint = if self.log_lines.is_empty() {
                                t(
                                    self.lang,
                                    "Belum ada output logcat. Isi application-id (atau aktifkan All-Process) lalu klik 'Mulai Logcat'.",
                                    "No logcat output yet. Enter an application-id (or enable All-Process) and click 'Start Logcat'.",
                                )
                            } else {
                                t(
                                    self.lang,
                                    "Tidak ada baris log yang cocok dengan filter aktif.",
                                    "No log lines match the active filter.",
                                )
                            };
                            ui.label(RichText::new(hint).monospace().size(12.0).color(TEXT_MUTED));
                        }
                    });
            });
    }
}
