use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use eframe::egui::{
    self, Align, Color32, FontId, Frame, Key, Layout, Margin, RichText, Rounding, Stroke,
    TextEdit, Vec2,
};

use crate::adb;
use crate::config::{Lang, RakitConfig};
use crate::device::{select_device, Device};

fn t(lang: Lang, id: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Id => id,
        Lang::En => en,
    }
}

const MAX_LOG_LINES: usize = 4000;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// Palet warna sesuai desain Rakit v0.1
const BG_MAIN: Color32 = Color32::from_rgb(13, 15, 18);
const BG_PANEL: Color32 = Color32::from_rgb(17, 20, 24);
const BG_CARD: Color32 = Color32::from_rgb(22, 26, 32);
const BG_HOVER: Color32 = Color32::from_rgb(30, 35, 43);
const BORDER: Color32 = Color32::from_rgb(38, 43, 51);
const TEXT_PRI: Color32 = Color32::from_rgb(230, 233, 238);
const TEXT_MUTED: Color32 = Color32::from_rgb(139, 148, 158);
const GREEN: Color32 = Color32::from_rgb(63, 185, 80);
const AMBER: Color32 = Color32::from_rgb(227, 179, 65);
const AMBER_BG: Color32 = Color32::from_rgb(24, 20, 13);
const AMBER_BORDER: Color32 = Color32::from_rgb(112, 84, 32);
const RED: Color32 = Color32::from_rgb(248, 81, 73);
const RED_BG: Color32 = Color32::from_rgb(28, 16, 18);
const RED_BORDER: Color32 = Color32::from_rgb(110, 42, 42);

const BLUE: Color32 = Color32::from_rgb(121, 192, 255);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Devices,
    Install,
    Apps,
    Logcat,
    Doctor,
}

#[derive(Clone)]
struct LogEntry {
    text: String,
    level: Option<adb::LogLevel>,
}

#[derive(Debug, Clone, Copy)]
enum AppAction {
    Launch,
    ForceStop,
    ClearData,
    Uninstall,
}

enum BgMsg {
    DoctorDone(DoctorState),
    ServerRestarted(DoctorState),
    DevicesDone(Result<Vec<Device>, String>),
    DeviceToolDone(Result<String, String>, bool),
    InstallDone(Result<String, String>),
    AppsDone(Result<Vec<String>, String>),
    AppActionDone(Result<String, String>, bool),
    LogLine(LogEntry),
    LogStatus(Option<u32>, String),
    LogStopped(Option<String>),
}

#[derive(Clone, Default)]
struct DoctorState {
    adb_path: Option<PathBuf>,
    adb_version_short: Option<String>,
    adb_version_lines: Vec<String>,
    server_ok: bool,
    error: Option<String>,
}

pub fn run_gui() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("rakit v0.1")
            .with_inner_size([1020.0, 640.0])
            .with_min_inner_size([820.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "rakit v0.1",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(RakitApp::new(cc.egui_ctx.clone())))
        }),
    )
}

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_MAIN;
    visuals.panel_fill = BG_MAIN;
    visuals.extreme_bg_color = BG_MAIN;
    visuals.faint_bg_color = BG_CARD;
    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRI);
    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRI);
    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(72, 82, 96));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRI);
    visuals.widgets.active.bg_fill = Color32::from_rgb(38, 45, 56);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(100, 115, 136));
    visuals.selection.bg_fill = Color32::from_rgb(36, 48, 66);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(90, 130, 190));
    ctx.set_visuals(visuals);
}

struct RakitApp {
    ctx: egui::Context,
    tx: Sender<BgMsg>,
    rx: Receiver<BgMsg>,

    tab: Tab,
    lang: Lang,
    selected_serial: Option<String>,
    show_cli_preview: bool,
    copied_until: Option<Instant>,
    show_palette: bool,
    palette_query: String,

    doctor: DoctorState,
    restarting_server: bool,
    custom_adb_path: Option<PathBuf>,
    devices: Vec<Device>,
    devices_error: Option<String>,
    loading_devices: bool,
    last_poll: Instant,
    wireless_addr: String,
    wireless_pair_addr: String,
    wireless_pair_code: String,
    device_tool_busy: bool,
    device_tool_result: Option<Result<String, String>>,

    apk_path: String,
    apk_allow_downgrade: bool,
    apk_grant_permissions: bool,
    apk_history: Vec<String>,
    installing: bool,
    install_result: Option<Result<String, String>>,

    apps: Vec<String>,
    apps_loading: bool,
    apps_error: Option<String>,
    apps_third_party_only: bool,
    apps_filter: String,
    apps_action_result: Option<Result<String, String>>,
    confirm_uninstall: Option<String>,

    app_id: String,
    log_lines: VecDeque<LogEntry>,
    log_running: bool,
    log_pid: Option<u32>,
    log_status: Option<String>,
    log_error: Option<String>,
    log_child: Arc<Mutex<Option<Child>>>,
    log_stop_flag: Arc<AtomicBool>,
    log_autoscroll: bool,
    log_auto_reconnect: bool,
    log_search: String,
    log_show_v: bool,
    log_show_d: bool,
    log_show_i: bool,
    log_show_w: bool,
    log_show_e: bool,
    log_copied_until: Option<Instant>,
}

impl RakitApp {
    fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let cfg = RakitConfig::load();
        let initial_apk = cfg.apk_history.first().cloned().unwrap_or_default();
        let mut app = Self {
            ctx,
            tx,
            rx,
            tab: Tab::Devices,
            lang: cfg.lang,
            selected_serial: None,
            show_cli_preview: cfg.show_cli_preview,
            copied_until: None,
            show_palette: false,
            palette_query: String::new(),
            doctor: DoctorState::default(),
            restarting_server: false,
            custom_adb_path: cfg.custom_adb_path.map(PathBuf::from),
            devices: Vec::new(),
            devices_error: None,
            loading_devices: false,
            last_poll: Instant::now(),
            wireless_addr: cfg.wireless_addr,
            wireless_pair_addr: String::new(),
            wireless_pair_code: String::new(),
            device_tool_busy: false,
            device_tool_result: None,
            apk_path: initial_apk,
            apk_allow_downgrade: cfg.apk_allow_downgrade,
            apk_grant_permissions: cfg.apk_grant_permissions,
            apk_history: cfg.apk_history,
            installing: false,
            install_result: None,
            apps: Vec::new(),
            apps_loading: false,
            apps_error: None,
            apps_third_party_only: true,
            apps_filter: String::new(),
            apps_action_result: None,
            confirm_uninstall: None,
            app_id: cfg.app_id,
            log_lines: VecDeque::with_capacity(MAX_LOG_LINES),
            log_running: false,
            log_pid: None,
            log_status: None,
            log_error: None,
            log_child: Arc::new(Mutex::new(None)),
            log_stop_flag: Arc::new(AtomicBool::new(false)),
            log_autoscroll: cfg.log_autoscroll,
            log_auto_reconnect: cfg.log_auto_reconnect,
            log_search: String::new(),
            log_show_v: true,
            log_show_d: true,
            log_show_i: true,
            log_show_w: true,
            log_show_e: true,
            log_copied_until: None,
        };
        app.refresh_doctor();
        app.refresh_devices();
        app
    }

    fn refresh_doctor(&self) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let mut st = DoctorState::default();
            match adb::find_adb(custom_adb.as_deref()) {
                Ok(path) => {
                    st.adb_path = Some(path.clone());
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
                        Err(e) => st.error = Some(e.to_string()),
                    }
                    match adb::check_server_connection(&path) {
                        Ok(()) => st.server_ok = true,
                        Err(e) => st.error = Some(e.to_string()),
                    }
                }
                Err(e) => st.error = Some(e.to_string()),
            }
            let _ = tx.send(BgMsg::DoctorDone(st));
            ctx.request_repaint();
        });
    }

    fn refresh_devices(&mut self) {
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

    fn start_install(&mut self) {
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
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), &format!("install {}", apk.display())) {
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

    fn save_config(&self) {
        let cfg = RakitConfig {
            lang: self.lang,
            custom_adb_path: self
                .custom_adb_path
                .as_ref()
                .map(|p| p.display().to_string()),
            app_id: self.app_id.trim().to_string(),
            wireless_addr: self.wireless_addr.trim().to_string(),
            apk_allow_downgrade: self.apk_allow_downgrade,
            apk_grant_permissions: self.apk_grant_permissions,
            show_cli_preview: self.show_cli_preview,
            log_autoscroll: self.log_autoscroll,
            log_auto_reconnect: self.log_auto_reconnect,
            apk_history: self.apk_history.clone(),
        };
        cfg.save();
    }

    fn push_apk_history(&mut self, path: &str) {
        let p = path.trim().to_string();
        if p.is_empty() {
            return;
        }
        self.apk_history.retain(|x| x != &p);
        self.apk_history.insert(0, p);
        self.apk_history.truncate(5);
        self.save_config();
    }

    fn restart_adb_server(&mut self) {
        if self.restarting_server {
            return;
        }
        self.restarting_server = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let mut st = DoctorState::default();
            match adb::find_adb(custom_adb.as_deref()) {
                Ok(path) => {
                    st.adb_path = Some(path.clone());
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
                Err(e) => st.error = Some(e.to_string()),
            }
            let _ = tx.send(BgMsg::ServerRestarted(st));
            ctx.request_repaint();
        });
    }

    fn run_wireless_connect(&mut self) {
        let addr = self.wireless_addr.trim().to_string();
        if addr.is_empty() {
            self.device_tool_result = Some(Err("Masukkan alamat IP:Port terlebih dahulu (contoh: 192.168.1.10:5555).".to_string()));
            return;
        }
        self.device_tool_busy = true;
        self.device_tool_result = None;
        self.save_config();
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

    fn run_wireless_pair(&mut self) {
        let addr = self.wireless_pair_addr.trim().to_string();
        let code = self.wireless_pair_code.trim().to_string();
        if addr.is_empty() || code.is_empty() {
            self.device_tool_result = Some(Err("Masukkan IP:Port pairing dan kode 6 digit.".to_string()));
            return;
        }
        self.device_tool_busy = true;
        self.device_tool_result = None;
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

    fn run_wireless_disconnect(&mut self) {
        self.device_tool_busy = true;
        self.device_tool_result = None;
        self.save_config();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let custom_adb = self.custom_adb_path.clone();
        thread::spawn(move || {
            let res = adb::find_adb(custom_adb.as_deref())
                .and_then(|p| adb::wireless_disconnect(&p, None))
                .map(|s| if s.is_empty() { "Semua perangkat wireless diputus.".to_string() } else { s })
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::DeviceToolDone(res, true));
            ctx.request_repaint();
        });
    }

    fn run_screenshot(&mut self, serial: String, dest: PathBuf) {
        self.device_tool_busy = true;
        self.device_tool_result = None;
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

    fn refresh_apps(&mut self) {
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

    fn run_app_action(&mut self, action: AppAction, app_id: String) {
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

    fn start_logs(&mut self) {
        self.stop_logs();
        let app_id = self.app_id.trim().to_string();
        if app_id.is_empty() {
            self.log_error = Some("Masukkan application-id terlebih dahulu (contoh: com.example.app).".to_string());
            return;
        }
        let dev = match select_device(&self.devices, self.selected_serial.as_deref(), &format!("logs {}", app_id)) {
            Ok(d) => d.clone(),
            Err(e) => {
                self.log_error = Some(e.to_string());
                return;
            }
        };

        self.log_running = true;
        self.log_error = None;
        self.log_pid = None;
        self.log_status = Some(format!("Memeriksa {} di {}...", app_id, dev.serial));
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

        // Cek pidof & logcat --pid dan dapatkan PID di thread agar UI tidak nge-freeze
        thread::spawn(move || {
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
                        text: format!("--- [rakit] Proses '{}' dimulai ulang (PID baru: {}) ---", app_id, pid),
                        level: None,
                    }));
                }
                first_attempt = false;

                let _ = tx.send(BgMsg::LogStatus(
                    Some(pid),
                    format!("Mengalirkan '{}' (PID {}) dari {}", app_id, pid, serial),
                ));
                ctx.request_repaint();

                let mut cmd = Command::new(&adb_path);
                cmd.args(["-s", &serial, "logcat", &format!("--pid={}", pid)])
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
                                if tx.send(BgMsg::LogLine(LogEntry { text: line, level })).is_err() {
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

    fn stop_logs(&mut self) {
        self.log_stop_flag.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.log_child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        self.log_running = false;
    }

    fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMsg::DoctorDone(st) => self.doctor = st,
                BgMsg::ServerRestarted(st) => {
                    self.restarting_server = false;
                    self.doctor = st;
                    self.refresh_devices();
                }
                BgMsg::DevicesDone(res) => {
                    self.loading_devices = false;
                    match res {
                        Ok(devs) => {
                            self.devices = devs;
                            self.devices_error = None;
                        }
                        Err(e) => self.devices_error = Some(e),
                    }
                }
                BgMsg::DeviceToolDone(res, should_refresh) => {
                    self.device_tool_busy = false;
                    self.device_tool_result = Some(res);
                    if should_refresh {
                        self.refresh_devices();
                    }
                }
                BgMsg::InstallDone(res) => {
                    self.installing = false;
                    self.install_result = Some(res);
                }
                BgMsg::AppsDone(res) => {
                    self.apps_loading = false;
                    match res {
                        Ok(list) => {
                            self.apps = list;
                            self.apps_error = None;
                        }
                        Err(e) => self.apps_error = Some(e),
                    }
                }
                BgMsg::AppActionDone(res, should_refresh) => {
                    self.apps_action_result = Some(res);
                    if should_refresh {
                        self.refresh_apps();
                    }
                }
                BgMsg::LogLine(entry) => {
                    if self.log_lines.len() >= MAX_LOG_LINES {
                        self.log_lines.pop_front();
                    }
                    self.log_lines.push_back(entry);
                }
                BgMsg::LogStatus(pid, status) => {
                    self.log_pid = pid;
                    self.log_status = Some(status);
                }
                BgMsg::LogStopped(err) => {
                    self.log_running = false;
                    if let Some(e) = err {
                        self.log_error = Some(e);
                    }
                }
            }
        }
    }

    fn cli_preview(&self) -> String {
        let serial_flag = self
            .selected_serial
            .as_deref()
            .map(|s| format!(" --serial {}", s))
            .unwrap_or_default();
        match self.tab {
            Tab::Devices => format!("rakit{} devices", serial_flag),
            Tab::Install => {
                let apk = if self.apk_path.trim().is_empty() {
                    "<file.apk>"
                } else {
                    self.apk_path.trim()
                };
                let mut extra = String::new();
                if self.apk_allow_downgrade {
                    extra.push_str(" -d");
                }
                if self.apk_grant_permissions {
                    extra.push_str(" -g");
                }
                format!("rakit{} install{} {}", serial_flag, extra, apk)
            }
            Tab::Apps => {
                let all_flag = if self.apps_third_party_only { "" } else { " --all" };
                format!("rakit{} apps{}", serial_flag, all_flag)
            }
            Tab::Logcat => {
                let app = if self.app_id.trim().is_empty() {
                    "<application-id>"
                } else {
                    self.app_id.trim()
                };
                format!("rakit{} logs {}", serial_flag, app)
            }
            Tab::Doctor => "rakit doctor".to_string(),
        }
    }

    fn log_matches_filter(&self, entry: &LogEntry) -> bool {
        let level_ok = match entry.level {
            Some(adb::LogLevel::Verbose) => self.log_show_v,
            Some(adb::LogLevel::Debug) => self.log_show_d,
            Some(adb::LogLevel::Info) => self.log_show_i,
            Some(adb::LogLevel::Warn) => self.log_show_w,
            Some(adb::LogLevel::Error) | Some(adb::LogLevel::Fatal) => self.log_show_e,
            None => true,
        };
        if !level_ok {
            return false;
        }
        let q = self.log_search.trim();
        if q.is_empty() {
            return true;
        }
        entry
            .text
            .to_ascii_lowercase()
            .contains(&q.to_ascii_lowercase())
    }
}

impl eframe::App for RakitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_messages();

        // Auto-poll perangkat setiap 3 detik
        if self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.refresh_devices();
        }
        ctx.request_repaint_after(Duration::from_secs(3));

        // Shortcut Ctrl+K untuk Command Palette
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::K)) {
            self.show_palette = !self.show_palette;
            self.palette_query.clear();
        }

        // Drag & drop file .apk dari OS ke jendela Rakit
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(path) = f.path {
                let is_apk = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("apk"))
                    .unwrap_or(false);
                if is_apk {
                    let s = path.display().to_string();
                    self.apk_path = s.clone();
                    self.push_apk_history(&s);
                    self.tab = Tab::Install;
                    break;
                }
            }
        }

        // Top Bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(14.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("rakit").strong().size(15.0).color(TEXT_PRI));
                    Frame::none()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(Rounding::same(4.0))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("v0.1").monospace().size(11.0).color(TEXT_MUTED));
                        });

                    ui.add_space(28.0);
                    ui.label(RichText::new("--serial").monospace().size(12.0).color(TEXT_MUTED));

                    let auto_lbl = t(self.lang, "Auto (tanpa --serial)", "Auto (no --serial)");
                    let selected_label = self
                        .selected_serial
                        .as_deref()
                        .unwrap_or(auto_lbl)
                        .to_string();
                    egui::ComboBox::from_id_salt("serial_picker")
                        .width(240.0)
                        .selected_text(RichText::new(selected_label).monospace().size(12.0))
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    self.selected_serial.is_none(),
                                    RichText::new(auto_lbl).monospace(),
                                )
                                .clicked()
                            {
                                self.selected_serial = None;
                            }
                            for d in &self.devices {
                                let label = match &d.model {
                                    Some(m) => format!("{}  ({})", d.serial, m),
                                    None => d.serial.clone(),
                                };
                                let active = self.selected_serial.as_deref() == Some(d.serial.as_str());
                                if ui
                                    .selectable_label(active, RichText::new(label).monospace())
                                    .clicked()
                                {
                                    self.selected_serial = Some(d.serial.clone());
                                }
                            }
                        });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (dot_color, adb_text) = match (&self.doctor.adb_path, &self.doctor.adb_version_short) {
                            (Some(_), Some(v)) => (GREEN, format!("adb {}", v)),
                            (Some(_), None) => (AMBER, t(self.lang, "adb ditemukan", "adb found").to_string()),
                            (None, _) => (RED, t(self.lang, "adb tidak ada", "adb missing").to_string()),
                        };
                        ui.label(RichText::new(adb_text).monospace().size(12.0).color(TEXT_MUTED));
                        ui.label(RichText::new("●").size(9.0).color(dot_color));
                        ui.add_space(10.0);
                        let lang_lbl = match self.lang {
                            Lang::Id => "ID",
                            Lang::En => "EN",
                        };
                        if ui
                            .button(RichText::new(lang_lbl).monospace().size(11.5))
                            .on_hover_text(t(self.lang, "Ganti bahasa (ID / EN)", "Switch language (ID / EN)"))
                            .clicked()
                        {
                            self.lang = match self.lang {
                                Lang::Id => Lang::En,
                                Lang::En => Lang::Id,
                            };
                            self.save_config();
                        }
                        if ui
                            .button(RichText::new(t(self.lang, "Perintah Ctrl+K", "Commands Ctrl+K")).size(12.0))
                            .clicked()
                        {
                            self.show_palette = true;
                            self.palette_query.clear();
                        }
                    });
                });
            });

        // Bottom Bar
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(12.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.show_cli_preview {
                        let cmd = self.cli_preview();
                        ui.label(RichText::new("$").monospace().size(12.0).color(AMBER));
                        ui.label(RichText::new(&cmd).monospace().size(12.0).color(TEXT_PRI));
                        let copied = self
                            .copied_until
                            .map(|t| t > Instant::now())
                            .unwrap_or(false);
                        let copy_lbl = if copied {
                            t(self.lang, "Tersalin ✓", "Copied ✓")
                        } else {
                            t(self.lang, "Salin", "Copy")
                        };
                        if ui
                            .add(egui::Button::new(RichText::new(copy_lbl).size(11.5).color(TEXT_MUTED)).frame(false))
                            .clicked()
                        {
                            ctx.copy_text(cmd);
                            self.copied_until = Some(Instant::now() + Duration::from_secs(2));
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Single binary · Rust")
                                .monospace()
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    });
                });
            });

        // Left Sidebar
        egui::SidePanel::left("sidebar")
            .exact_width(185.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(8.0, 12.0)),
            )
            .show(ctx, |ui| {
                let nav = [
                    (Tab::Devices, t(self.lang, "Perangkat", "Devices"), Some(self.devices.len())),
                    (Tab::Install, t(self.lang, "Pasang APK", "Install APK"), None),
                    (Tab::Apps, t(self.lang, "Aplikasi", "Apps"), None),
                    (Tab::Logcat, "Logcat", None),
                    (Tab::Doctor, "Doctor", None),
                ];

                for (tab, label, badge) in nav {
                    let active = self.tab == tab;
                    let fill = if active { BG_CARD } else { Color32::TRANSPARENT };
                    let text_col = if active { TEXT_PRI } else { TEXT_MUTED };
                    let resp = Frame::none()
                        .fill(fill)
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(10.0, 7.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(label).size(13.0).color(text_col));
                                if let Some(count) = badge {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(count.to_string())
                                                .monospace()
                                                .size(12.0)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        self.tab = tab;
                        if tab == Tab::Apps && self.apps.is_empty() && !self.apps_loading {
                            self.refresh_apps();
                        }
                    }
                    ui.add_space(2.0);
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    let sign = if self.show_cli_preview { "−" } else { "+" };
                    let r = Frame::none()
                        .fill(BG_MAIN)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("CLI Preview").size(12.0).color(TEXT_MUTED));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(sign).monospace().size(13.0).color(TEXT_MUTED));
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if r.clicked() {
                        self.show_cli_preview = !self.show_cli_preview;
                    }
                });
            });

        // Main Content
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_MAIN).inner_margin(Margin::symmetric(24.0, 18.0)))
            .show(ctx, |ui| match self.tab {
                Tab::Devices => self.ui_devices(ui),
                Tab::Install => self.ui_install(ui),
                Tab::Apps => self.ui_apps(ui),
                Tab::Logcat => self.ui_logcat(ui),
                Tab::Doctor => self.ui_doctor(ui),
            });

        // Command Palette Modal (Ctrl+K)
        if self.show_palette {
            self.ui_palette(ctx);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_logs();
        self.save_config();
    }
}

impl RakitApp {
    fn ui_devices(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(t(self.lang, "Perangkat", "Devices")).strong().size(17.0).color(TEXT_PRI));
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
                self.ui_wireless_adb_card(ui);
            }
            return;
        }

        let mut pick_serial: Option<String> = None;
        let mut open_logcat_serial: Option<String> = None;
        let mut screenshot_target: Option<String> = None;

        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .show(ui, |ui| {
                // Header tabel
                Frame::none()
                    .fill(BG_CARD)
                    .inner_margin(Margin::symmetric(14.0, 9.0))
                    .show(ui, |ui| {
                        ui.columns(4, |cols| {
                            cols[0].label(RichText::new("SERIAL").monospace().size(11.0).color(TEXT_MUTED));
                            cols[1].label(RichText::new("STATUS").monospace().size(11.0).color(TEXT_MUTED));
                            cols[2].label(RichText::new("MODEL").monospace().size(11.0).color(TEXT_MUTED));
                            cols[3].horizontal(|ui| {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(t(self.lang, "AKSI", "ACTIONS")).monospace().size(11.0).color(TEXT_MUTED));
                                });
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
                            ui.columns(4, |cols| {
                                cols[0].label(RichText::new(&d.serial).monospace().size(12.5).color(TEXT_PRI));

                                let (dot, st_col) = match d.state.as_str() {
                                    "device" => (GREEN, GREEN),
                                    "unauthorized" => (AMBER, AMBER),
                                    _ => (RED, RED),
                                };
                                cols[1].horizontal(|ui| {
                                    ui.label(RichText::new("●").size(9.0).color(dot));
                                    ui.label(RichText::new(&d.state).monospace().size(12.5).color(st_col));
                                });

                                cols[2].label(
                                    RichText::new(d.model.as_deref().unwrap_or("-"))
                                        .monospace()
                                        .size(12.5)
                                        .color(TEXT_MUTED),
                                );

                                cols[3].horizontal(|ui| {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .add_enabled(
                                                d.state == "device" && !self.device_tool_busy,
                                                egui::Button::new("Screenshot"),
                                            )
                                            .clicked()
                                        {
                                            screenshot_target = Some(d.serial.clone());
                                        }
                                        if ui.button("Logcat").clicked() {
                                            open_logcat_serial = Some(d.serial.clone());
                                        }
                                        let pakai_lbl = if is_selected {
                                            t(self.lang, "Dipakai ✓", "Active ✓")
                                        } else {
                                            t(self.lang, "Pakai", "Use")
                                        };
                                        if ui.button(pakai_lbl).clicked() {
                                            pick_serial = Some(d.serial.clone());
                                        }
                                    });
                                });
                            });
                        });
                }
            });

        if let Some(s) = pick_serial {
            self.selected_serial = Some(s);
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

        ui.add_space(14.0);
        self.ui_wireless_adb_card(ui);
    }

    fn ui_wireless_adb_card(&mut self, ui: &mut egui::Ui) {
        Frame::none()
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Wireless ADB (Wi-Fi)")
                        .strong()
                        .size(13.5)
                        .color(TEXT_PRI),
                );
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
                        .add_enabled(!self.device_tool_busy, egui::Button::new("Connect"))
                        .clicked()
                    {
                        self.run_wireless_connect();
                    }
                    if ui
                        .add_enabled(!self.device_tool_busy, egui::Button::new("Disconnect All"))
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
                            .hint_text("Kode 6 digit")
                            .font(FontId::monospace(12.0))
                            .desired_width(110.0),
                    );
                    if ui
                        .add_enabled(!self.device_tool_busy, egui::Button::new("Pair"))
                        .clicked()
                    {
                        self.run_wireless_pair();
                    }
                });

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

    fn ui_install(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(t(self.lang, "Pasang APK", "Install APK")).strong().size(17.0).color(TEXT_PRI));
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
                banner(ui, AMBER_BG, AMBER_BORDER, AMBER, t(self.lang, "[perangkat]", "[device]"), &e.to_string());
            }
        }

        ui.add_space(14.0);
        ui.label(RichText::new(t(self.lang, "Berkas APK lokal", "Local APK file")).size(12.5).color(TEXT_MUTED));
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
                }
            }
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.apk_allow_downgrade, t(self.lang, "Izinkan downgrade (-d)", "Allow downgrade (-d)"));
            ui.checkbox(
                &mut self.apk_grant_permissions,
                t(self.lang, "Berikan semua izin runtime (-g)", "Grant all runtime permissions (-g)"),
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

        if !self.apk_history.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new(t(self.lang, "APK Terakhir:", "Recent APKs:")).size(12.0).color(TEXT_MUTED));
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
                Ok(msg) => banner(ui, Color32::from_rgb(15, 28, 20), Color32::from_rgb(42, 95, 56), GREEN, "[sukses]", msg),
                Err(err) => banner(ui, RED_BG, RED_BORDER, RED, "[gagal]", err),
            }
        }
    }

    fn ui_apps(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(t(self.lang, "Aplikasi Terpasang", "Installed Apps")).strong().size(17.0).color(TEXT_PRI));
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
            banner(ui, AMBER_BG, AMBER_BORDER, AMBER, t(self.lang, "[perangkat]", "[device]"), &e.to_string());
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.apps_filter)
                    .hint_text(t(self.lang, "Cari package (contoh: com.example)...", "Search package (e.g. com.example)..."))
                    .font(FontId::monospace(12.5))
                    .desired_width(280.0),
            );
            if ui
                .checkbox(&mut self.apps_third_party_only, t(self.lang, "Hanya aplikasi pengguna (-3)", "User apps only (-3)"))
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
        let mut pending_action: Option<(AppAction, String)> = None;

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
                        if filtered.is_empty() {
                            let msg = if self.apps_loading {
                                t(self.lang, "Memuat daftar paket...", "Loading package list...")
                            } else if self.apps.is_empty() {
                                t(self.lang, "Belum ada daftar aplikasi. Klik 'Muat ulang'.", "No apps loaded yet. Click 'Refresh'.")
                            } else {
                                t(self.lang, "Tidak ada package yang cocok dengan filter.", "No packages match the filter.")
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
                                        let is_confirming = self.confirm_uninstall.as_deref() == Some(pkg.as_str());
                                        if is_confirming {
                                            if ui.button(t(self.lang, "Batal", "Cancel")).clicked() {
                                                self.confirm_uninstall = None;
                                            }
                                            if ui
                                                .button(RichText::new(t(self.lang, "Yakin Hapus?", "Confirm?")).color(RED))
                                                .clicked()
                                            {
                                                pending_action = Some((AppAction::Uninstall, pkg.clone()));
                                                self.confirm_uninstall = None;
                                            }
                                        } else {
                                            if ui.button("Uninstall").clicked() {
                                                self.confirm_uninstall = Some(pkg.clone());
                                            }
                                            if ui.button("Clear").clicked() {
                                                pending_action = Some((AppAction::ClearData, pkg.clone()));
                                            }
                                            if ui.button("Stop").clicked() {
                                                pending_action = Some((AppAction::ForceStop, pkg.clone()));
                                            }
                                            if ui.button(t(self.lang, "Buka", "Launch")).clicked() {
                                                pending_action = Some((AppAction::Launch, pkg.clone()));
                                            }
                                            if ui.button("Logcat").clicked() {
                                                start_logcat_pkg = Some(pkg.clone());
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
            self.tab = Tab::Logcat;
            self.start_logs();
        }
        if let Some((act, pkg)) = pending_action {
            self.run_app_action(act, pkg);
        }
    }

    fn ui_logcat(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Logcat").strong().size(17.0).color(TEXT_PRI));
                ui.label(
                    RichText::new("adb -s <SERIAL> logcat --pid=PID")
                        .monospace()
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(t(self.lang, "Bersihkan", "Clear")).clicked() {
                    self.log_lines.clear();
                }
                if ui.button(t(self.lang, "Simpan...", "Save...")).clicked() {
                    let filtered_text: String = self
                        .log_lines
                        .iter()
                        .filter(|e| self.log_matches_filter(e))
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
                    t(self.lang, "Tersalin ✓", "Copied ✓")
                } else {
                    t(self.lang, "Salin", "Copy")
                };
                if ui.button(copy_lbl).clicked() {
                    let filtered_text: String = self
                        .log_lines
                        .iter()
                        .filter(|e| self.log_matches_filter(e))
                        .map(|e| e.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx().copy_text(filtered_text);
                    self.log_copied_until = Some(Instant::now() + Duration::from_secs(2));
                }
                ui.checkbox(&mut self.log_autoscroll, "Auto-scroll");
                ui.checkbox(&mut self.log_auto_reconnect, "Auto-PID");
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Application ID:").color(TEXT_MUTED));
            ui.add(
                TextEdit::singleline(&mut self.app_id)
                    .hint_text("com.example.app")
                    .font(FontId::monospace(12.5))
                    .desired_width(240.0),
            );
            if self.log_running {
                if ui.button(t(self.lang, "Hentikan", "Stop")).clicked() {
                    self.stop_logs();
                }
            } else if ui.button(t(self.lang, "Mulai Logcat", "Start Logcat")).clicked() {
                self.start_logs();
            }

            ui.add_space(10.0);
            ui.add(
                TextEdit::singleline(&mut self.log_search)
                    .hint_text(t(self.lang, "Filter teks log...", "Filter log text..."))
                    .font(FontId::monospace(12.0))
                    .desired_width(180.0),
            );
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Level:").size(12.0).color(TEXT_MUTED));
            level_toggle(ui, "V", &mut self.log_show_v, TEXT_MUTED);
            level_toggle(ui, "D", &mut self.log_show_d, BLUE);
            level_toggle(ui, "I", &mut self.log_show_i, GREEN);
            level_toggle(ui, "W", &mut self.log_show_w, AMBER);
            level_toggle(ui, "E", &mut self.log_show_e, RED);
        });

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
                            if !self.log_matches_filter(entry) {
                                continue;
                            }
                            shown += 1;
                            let col = match entry.level {
                                Some(adb::LogLevel::Error) | Some(adb::LogLevel::Fatal) => RED,
                                Some(adb::LogLevel::Warn) => AMBER,
                                Some(adb::LogLevel::Info) => GREEN,
                                Some(adb::LogLevel::Debug) => BLUE,
                                Some(adb::LogLevel::Verbose) => TEXT_MUTED,
                                None => AMBER,
                            };
                            ui.label(RichText::new(&entry.text).monospace().size(11.5).color(col));
                        }
                        if shown == 0 {
                            let hint = if self.log_lines.is_empty() {
                                t(
                                    self.lang,
                                    "Belum ada output logcat. Isi application-id (atau pilih dari tab Aplikasi) lalu klik 'Mulai Logcat'.",
                                    "No logcat output yet. Enter an application-id (or pick from the Apps tab) and click 'Start Logcat'.",
                                )
                            } else {
                                t(
                                    self.lang,
                                    "Tidak ada baris log yang cocok dengan filter level/pencarian.",
                                    "No log lines match the active level/search filter.",
                                )
                            };
                            ui.label(RichText::new(hint).monospace().size(12.0).color(TEXT_MUTED));
                        }
                    });
            });
    }

    fn ui_doctor(&mut self, ui: &mut egui::Ui) {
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
                    "Restart ADB Server"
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
                    ui.label(RichText::new(t(self.lang, "Lokasi ADB   :", "ADB Location :")).monospace().color(TEXT_MUTED));
                    ui.label(RichText::new(path_str).monospace().color(path_col));
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t(self.lang, "Server ADB   :", "ADB Server   :")).monospace().color(TEXT_MUTED));
                    let (st, col) = if self.doctor.server_ok {
                        (t(self.lang, "Terhubung", "Connected"), GREEN)
                    } else {
                        (t(self.lang, "Belum terhubung", "Not connected"), RED)
                    };
                    ui.label(RichText::new(st).monospace().color(col));
                });

                if !self.doctor.adb_version_lines.is_empty() {
                    ui.add_space(10.0);
                    ui.label(RichText::new(t(self.lang, "Versi ADB:", "ADB Version:")).monospace().color(TEXT_MUTED));
                    for line in &self.doctor.adb_version_lines {
                        ui.label(RichText::new(format!("  {}", line)).monospace().size(12.0).color(TEXT_PRI));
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

    fn ui_adb_missing_actions(&mut self, ui: &mut egui::Ui) {
        Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(t(self.lang, "ADB belum ditemukan otomatis", "ADB not found automatically"))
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
                    if ui.button("Download Platform-Tools (ZIP)").clicked() {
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

    fn ui_palette(&mut self, ctx: &egui::Context) {
        egui::Window::new("Perintah Cepat")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
            .fixed_size(Vec2::new(420.0, 220.0))
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(72, 82, 96)))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                let resp = ui.add(
                    TextEdit::singleline(&mut self.palette_query)
                        .hint_text(t(self.lang, "Ketik perintah... (Esc untuk tutup)", "Type a command... (Esc to close)"))
                        .font(FontId::monospace(13.0))
                        .desired_width(ui.available_width()),
                );
                resp.request_focus();
                ui.add_space(8.0);

                let q = self.palette_query.to_ascii_lowercase();
                let actions = [
                    (t(self.lang, "Perangkat — lihat daftar perangkat", "Devices — view connected devices"), 0),
                    (t(self.lang, "Pasang APK — install -r ke perangkat", "Install APK — install -r to device"), 1),
                    (t(self.lang, "Aplikasi — kelola paket terpasang", "Apps — manage installed packages"), 2),
                    (t(self.lang, "Logcat — stream log aplikasi", "Logcat — stream app logs"), 3),
                    (t(self.lang, "Doctor — cek ADB & server", "Doctor — check ADB & server"), 4),
                    (t(self.lang, "Muat ulang perangkat (adb devices -l)", "Refresh devices (adb devices -l)"), 5),
                ];

                for (label, id) in actions {
                    if !q.is_empty() && !label.to_ascii_lowercase().contains(&q) {
                        continue;
                    }
                    if ui.selectable_label(false, RichText::new(label).size(12.5)).clicked() {
                        match id {
                            0 => self.tab = Tab::Devices,
                            1 => self.tab = Tab::Install,
                            2 => {
                                self.tab = Tab::Apps;
                                if self.apps.is_empty() && !self.apps_loading {
                                    self.refresh_apps();
                                }
                            }
                            3 => self.tab = Tab::Logcat,
                            4 => self.tab = Tab::Doctor,
                            5 => self.refresh_devices(),
                            _ => {}
                        }
                        self.show_palette = false;
                    }
                }

                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.show_palette = false;
                }
            });
    }
}

fn level_toggle(ui: &mut egui::Ui, label: &str, active: &mut bool, color: Color32) {
    let text = if *active {
        RichText::new(label).monospace().strong().size(11.5).color(color)
    } else {
        RichText::new(label).monospace().size(11.5).color(TEXT_MUTED)
    };
    let btn = egui::Button::new(text)
        .fill(if *active { BG_CARD } else { BG_MAIN })
        .stroke(Stroke::new(1.0_f32, if *active { color } else { BORDER }));
    if ui.add(btn).clicked() {
        *active = !*active;
    }
}

fn banner(
    ui: &mut egui::Ui,
    bg: Color32,
    border: Color32,
    accent: Color32,
    tag: &str,
    msg: &str,
) {
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(5.0))
        .inner_margin(Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tag).monospace().strong().size(12.0).color(accent));
                ui.label(RichText::new(msg).size(12.5).color(TEXT_PRI));
            });
        });
}
