mod apps;
mod devices;
mod doctor;
mod files;
mod help;
mod install;
mod logcat;
mod tools;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, FontId, Frame, Key, Layout, Margin, RichText, Rounding, Stroke, TextEdit,
    Vec2,
};

use crate::adb::{
    self, DeviceDetails, DiscoveredWirelessDevice, ForwardDirection, LocalApkInfo, PackageInfo,
    PortForwardRule, RemoteFileEntry,
};
use crate::config::{Lang, RakitConfig};
use crate::device::{select_device, Device, DeviceFormFactor};
use crate::pattern::RegexMatcher;
use crate::reverse::ApkZipSummary;

pub(super) fn t(lang: Lang, id: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Id => id,
        Lang::En => en,
    }
}

pub(super) const MAX_LOG_LINES: usize = 4000;
const LOGO_ICO: &[u8] = include_bytes!("../../screen/rakit.ico");
const SPLASH_PNG: &[u8] = include_bytes!("../../screen/rakit-splash.png");

fn extract_png_from_ico(ico: &[u8]) -> Option<&[u8]> {
    if ico.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if ico.len() < 6 + count * 16 {
        return None;
    }
    let mut best: Option<&[u8]> = None;
    for i in 0..count {
        let off = 6 + i * 16;
        let size = u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]]) as usize;
        let img_off = u32::from_le_bytes([ico[off + 12], ico[off + 13], ico[off + 14], ico[off + 15]]) as usize;
        let Some(slice) = ico.get(img_off..img_off.saturating_add(size)) else {
            continue;
        };
        if slice.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            if best.map(|b| slice.len() > b.len()).unwrap_or(true) {
                best = Some(slice);
            }
        }
    }
    best
}

#[cfg(windows)]
pub(super) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(super) const BG_MAIN: Color32 = Color32::from_rgb(13, 15, 18);
pub(super) const BG_PANEL: Color32 = Color32::from_rgb(17, 20, 24);
pub(super) const BG_CARD: Color32 = Color32::from_rgb(22, 26, 32);
pub(super) const BG_HOVER: Color32 = Color32::from_rgb(30, 35, 43);
pub(super) const BORDER: Color32 = Color32::from_rgb(38, 43, 51);
pub(super) const TEXT_PRI: Color32 = Color32::from_rgb(230, 233, 238);
pub(super) const TEXT_MUTED: Color32 = Color32::from_rgb(139, 148, 158);
pub(super) const GREEN: Color32 = Color32::from_rgb(63, 185, 80);
pub(super) const AMBER: Color32 = Color32::from_rgb(227, 179, 65);
pub(super) const AMBER_BG: Color32 = Color32::from_rgb(24, 20, 13);
pub(super) const AMBER_BORDER: Color32 = Color32::from_rgb(112, 84, 32);
pub(super) const RED: Color32 = Color32::from_rgb(248, 81, 73);
pub(super) const RED_BG: Color32 = Color32::from_rgb(28, 16, 18);
pub(super) const RED_BORDER: Color32 = Color32::from_rgb(110, 42, 42);
pub(super) const BLUE: Color32 = Color32::from_rgb(121, 192, 255);
pub(super) const CRASH_BG: Color32 = Color32::from_rgb(46, 18, 22);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Devices,
    Install,
    Apps,
    Logcat,
    Files,
    Tools,
    Doctor,
    Help,
}

#[derive(Clone)]
pub(super) struct LogEntry {
    pub(super) text: String,
    pub(super) level: Option<adb::LogLevel>,
    pub(super) is_crash: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum AppAction {
    Launch,
    ForceStop,
    ClearData,
    Uninstall,
}

pub(super) enum BgMsg {
    DoctorDone(DoctorState),
    ServerRestarted(DoctorState),
    DevicesDone(Result<Vec<Device>, String>),
    DeviceDetailsDone(String, Result<DeviceDetails, String>),
    DeviceToolDone(Result<String, String>, bool),
    WirelessScanDone(Result<Vec<DiscoveredWirelessDevice>, String>),
    AvdsDone(Result<Vec<String>, String>),
    ScreenRecordDone(Result<String, String>),
    InstallDone(Result<String, String>),
    LocalApkInfoDone(Result<LocalApkInfo, String>),
    ApkContentsDone(Result<ApkZipSummary, String>),
    ReverseActionDone(Result<String, String>),
    PulledForReverse(Result<PathBuf, String>),
    AppsDone(Result<Vec<String>, String>),
    AppActionDone(Result<String, String>, bool),
    PackageInfoDone(Result<PackageInfo, String>),
    PermissionUpdated(String, Result<(), String>),
    PortForwardsDone(Result<Vec<PortForwardRule>, String>),
    ToolActionDone(Result<String, String>, bool),
    FilesDone(Result<Vec<RemoteFileEntry>, String>),
    FileActionDone(Result<String, String>, bool),
    LogLine(LogEntry),
    LogStatus(Option<u32>, String),
    LogStopped(Option<String>),
}

#[derive(Clone, Default)]
pub(super) struct DoctorState {
    pub(super) adb_path: Option<PathBuf>,
    pub(super) adb_version_short: Option<String>,
    pub(super) adb_version_lines: Vec<String>,
    pub(super) server_ok: bool,
    pub(super) scrcpy_path: Option<PathBuf>,
    pub(super) emulator_path: Option<PathBuf>,
    pub(super) jadx_gui_path: Option<PathBuf>,
    pub(super) jadx_cli_path: Option<PathBuf>,
    pub(super) apktool_path: Option<PathBuf>,
    pub(super) error: Option<String>,
}

pub fn run_gui() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("rakit v0.1")
        .with_inner_size([1060.0, 680.0])
        .with_min_inner_size([840.0, 520.0]);

    if let Some(png) = extract_png_from_ico(LOGO_ICO) {
        if let Ok(icon) = eframe::icon_data::from_png_bytes(png) {
            viewport = viewport.with_icon(Arc::new(icon));
        }
    }

    let options = eframe::NativeOptions {
        viewport,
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

pub(super) struct RakitApp {
    pub(super) ctx: egui::Context,
    pub(super) logo_texture: Option<egui::TextureHandle>,
    pub(super) splash_texture: Option<egui::TextureHandle>,
    pub(super) splash_started: Instant,
    pub(super) splash_until: Instant,
    pub(super) tx: Sender<BgMsg>,
    pub(super) rx: Receiver<BgMsg>,

    pub(super) tab: Tab,
    pub(super) lang: Lang,
    pub(super) selected_serial: Option<String>,
    pub(super) show_cli_preview: bool,
    pub(super) copied_until: Option<Instant>,
    pub(super) show_palette: bool,
    pub(super) palette_query: String,

    pub(super) doctor: DoctorState,
    pub(super) restarting_server: bool,
    pub(super) custom_adb_path: Option<PathBuf>,

    pub(super) devices: Vec<Device>,
    pub(super) devices_error: Option<String>,
    pub(super) loading_devices: bool,
    pub(super) last_poll: Instant,
    pub(super) wireless_addr: String,
    pub(super) wireless_history: Vec<String>,
    pub(super) wireless_pair_addr: String,
    pub(super) wireless_pair_code: String,
    pub(super) wireless_scanning: bool,
    pub(super) wireless_discovered: Vec<DiscoveredWirelessDevice>,
    pub(super) wireless_scan_done_once: bool,
    pub(super) scrcpy_path: Option<PathBuf>,
    pub(super) emulator_path: Option<PathBuf>,
    pub(super) avds: Vec<String>,
    pub(super) avds_loading: bool,
    pub(super) avd_cold_boot: bool,
    pub(super) device_tool_busy: bool,
    pub(super) device_tool_status: Option<String>,
    pub(super) device_tool_result: Option<Result<String, String>>,
    pub(super) pending_wireless_connect: Option<String>,
    pub(super) device_details: Option<DeviceDetails>,
    pub(super) device_details_loading: bool,
    pub(super) device_details_error: Option<String>,
    pub(super) show_device_details: bool,
    pub(super) screenrecord_active: bool,
    pub(super) screenrecord_serial: Option<String>,
    pub(super) screenrecord_started_at: Option<Instant>,
    pub(super) screenrecord_child: Arc<Mutex<Option<Child>>>,
    pub(super) screenrecord_dest: Option<PathBuf>,

    pub(super) apk_path: String,
    pub(super) apk_allow_downgrade: bool,
    pub(super) apk_grant_permissions: bool,
    pub(super) apk_history: Vec<String>,
    pub(super) split_apks: Vec<PathBuf>,
    pub(super) local_apk_info: Option<Result<LocalApkInfo, String>>,
    pub(super) local_apk_inspecting: bool,
    pub(super) apk_contents: Option<Result<ApkZipSummary, String>>,
    pub(super) apk_contents_loading: bool,
    pub(super) apk_contents_filter: String,
    pub(super) reverse_busy: bool,
    pub(super) reverse_result: Option<Result<String, String>>,
    pub(super) reverse_selected_app: String,
    pub(super) reverse_app_filter: String,
    pub(super) jadx_gui_path: Option<PathBuf>,
    pub(super) jadx_cli_path: Option<PathBuf>,
    pub(super) apktool_path: Option<PathBuf>,
    pub(super) installing: bool,
    pub(super) install_result: Option<Result<String, String>>,

    pub(super) apps: Vec<String>,
    pub(super) apps_loading: bool,
    pub(super) apps_error: Option<String>,
    pub(super) apps_third_party_only: bool,
    pub(super) apps_filter: String,
    pub(super) apps_action_result: Option<Result<String, String>>,
    pub(super) confirm_uninstall: Option<String>,
    pub(super) selected_pkg_info: Option<PackageInfo>,
    pub(super) pkg_info_loading: bool,

    pub(super) app_id: String,
    pub(super) log_app_filter: String,
    pub(super) log_lines: VecDeque<LogEntry>,
    pub(super) log_running: bool,
    pub(super) log_pid: Option<u32>,
    pub(super) log_status: Option<String>,
    pub(super) log_error: Option<String>,
    pub(super) log_child: Arc<Mutex<Option<Child>>>,
    pub(super) log_stop_flag: Arc<AtomicBool>,
    pub(super) log_autoscroll: bool,
    pub(super) log_auto_reconnect: bool,
    pub(super) log_all_processes: bool,
    pub(super) log_search: String,
    pub(super) log_use_regex: bool,
    pub(super) log_regex_error: Option<String>,
    pub(super) log_crashes_only: bool,
    pub(super) log_show_v: bool,
    pub(super) log_show_d: bool,
    pub(super) log_show_i: bool,
    pub(super) log_show_w: bool,
    pub(super) log_show_e: bool,
    pub(super) log_copied_until: Option<Instant>,

    pub(super) port_forwards: Vec<PortForwardRule>,
    pub(super) port_forwards_loading: bool,
    pub(super) port_direction: ForwardDirection,
    pub(super) port_first: String,
    pub(super) port_second: String,
    pub(super) deeplink_uri: String,
    pub(super) deeplink_history: Vec<String>,
    pub(super) deeplink_package: String,
    pub(super) intent_action: String,
    pub(super) intent_component: String,
    pub(super) input_text: String,
    pub(super) battery_sim_level: u8,
    pub(super) tools_result: Option<Result<String, String>>,
    pub(super) tools_busy: bool,

    pub(super) files_path: String,
    pub(super) files_entries: Vec<RemoteFileEntry>,
    pub(super) files_loading: bool,
    pub(super) files_busy: bool,
    pub(super) files_error: Option<String>,
    pub(super) files_action_result: Option<Result<String, String>>,
    pub(super) confirm_delete_file: Option<String>,
}

impl RakitApp {
    fn new(ctx: egui::Context) -> Self {
        let logo_texture = extract_png_from_ico(LOGO_ICO)
            .and_then(|png| eframe::icon_data::from_png_bytes(png).ok())
            .map(|icon| {
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                ctx.load_texture("rakit_logo", color_image, egui::TextureOptions::LINEAR)
            });
        let splash_texture = eframe::icon_data::from_png_bytes(SPLASH_PNG).ok().map(|img| {
            let color_image = egui::ColorImage::from_rgba_unmultiplied(
                [img.width as usize, img.height as usize],
                &img.rgba,
            );
            ctx.load_texture("rakit_splash", color_image, egui::TextureOptions::LINEAR)
        });
        let (tx, rx) = mpsc::channel();
        let cfg = RakitConfig::load();
        let initial_apk = cfg.apk_history.first().cloned().unwrap_or_default();
        let now = Instant::now();
        let mut app = Self {
            ctx,
            logo_texture,
            splash_texture,
            splash_started: now,
            splash_until: now + Duration::from_millis(1100),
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
            wireless_history: cfg.wireless_history,
            wireless_pair_addr: String::new(),
            wireless_pair_code: String::new(),
            wireless_scanning: false,
            wireless_discovered: Vec::new(),
            wireless_scan_done_once: false,
            scrcpy_path: None,
            emulator_path: None,
            avds: Vec::new(),
            avds_loading: false,
            avd_cold_boot: false,
            device_tool_busy: false,
            device_tool_status: None,
            device_tool_result: None,
            pending_wireless_connect: None,
            device_details: None,
            device_details_loading: false,
            device_details_error: None,
            show_device_details: true,
            screenrecord_active: false,
            screenrecord_serial: None,
            screenrecord_started_at: None,
            screenrecord_child: Arc::new(Mutex::new(None)),
            screenrecord_dest: None,
            apk_path: initial_apk,
            apk_allow_downgrade: cfg.apk_allow_downgrade,
            apk_grant_permissions: cfg.apk_grant_permissions,
            apk_history: cfg.apk_history,
            split_apks: Vec::new(),
            local_apk_info: None,
            local_apk_inspecting: false,
            apk_contents: None,
            apk_contents_loading: false,
            apk_contents_filter: String::new(),
            reverse_busy: false,
            reverse_result: None,
            reverse_selected_app: String::new(),
            reverse_app_filter: String::new(),
            jadx_gui_path: None,
            jadx_cli_path: None,
            apktool_path: None,
            installing: false,
            install_result: None,
            apps: Vec::new(),
            apps_loading: false,
            apps_error: None,
            apps_third_party_only: true,
            apps_filter: String::new(),
            apps_action_result: None,
            confirm_uninstall: None,
            selected_pkg_info: None,
            pkg_info_loading: false,
            app_id: cfg.app_id,
            log_app_filter: String::new(),
            log_lines: VecDeque::with_capacity(MAX_LOG_LINES),
            log_running: false,
            log_pid: None,
            log_status: None,
            log_error: None,
            log_child: Arc::new(Mutex::new(None)),
            log_stop_flag: Arc::new(AtomicBool::new(false)),
            log_autoscroll: cfg.log_autoscroll,
            log_auto_reconnect: cfg.log_auto_reconnect,
            log_all_processes: false,
            log_search: String::new(),
            log_use_regex: false,
            log_regex_error: None,
            log_crashes_only: false,
            log_show_v: true,
            log_show_d: true,
            log_show_i: true,
            log_show_w: true,
            log_show_e: true,
            log_copied_until: None,
            port_forwards: Vec::new(),
            port_forwards_loading: false,
            port_direction: ForwardDirection::Reverse,
            port_first: "tcp:8080".to_string(),
            port_second: "tcp:8080".to_string(),
            deeplink_uri: String::new(),
            deeplink_history: cfg.deeplink_history,
            deeplink_package: String::new(),
            intent_action: "android.intent.action.VIEW".to_string(),
            intent_component: String::new(),
            input_text: String::new(),
            battery_sim_level: 50,
            tools_result: None,
            tools_busy: false,
            files_path: "/sdcard".to_string(),
            files_entries: Vec::new(),
            files_loading: false,
            files_busy: false,
            files_error: None,
            files_action_result: None,
            confirm_delete_file: None,
        };
        app.refresh_doctor();
        app.refresh_devices();
        app
    }

    pub(super) fn save_config(&self) {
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
            wireless_history: self.wireless_history.clone(),
            deeplink_history: self.deeplink_history.clone(),
        };
        cfg.save();
    }

    pub(super) fn push_deeplink_history(&mut self, uri: &str) {
        let u = uri.trim().to_string();
        if u.is_empty() {
            return;
        }
        self.deeplink_history.retain(|x| x != &u);
        self.deeplink_history.insert(0, u);
        self.deeplink_history.truncate(5);
        self.save_config();
    }

    pub(super) fn push_wireless_history(&mut self, addr: &str) {
        let a = addr.trim().to_string();
        if a.is_empty() {
            return;
        }
        self.wireless_history.retain(|x| x != &a);
        self.wireless_history.insert(0, a);
        self.wireless_history.truncate(5);
        self.save_config();
    }

    pub(super) fn push_apk_history(&mut self, path: &str) {
        let p = path.trim().to_string();
        if p.is_empty() {
            return;
        }
        self.apk_history.retain(|x| x != &p);
        self.apk_history.insert(0, p);
        self.apk_history.truncate(5);
        self.save_config();
    }

    fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMsg::DoctorDone(st) => {
                    self.scrcpy_path = st.scrcpy_path.clone();
                    let emu_changed = self.emulator_path != st.emulator_path;
                    self.emulator_path = st.emulator_path.clone();
                    self.jadx_gui_path = st.jadx_gui_path.clone();
                    self.jadx_cli_path = st.jadx_cli_path.clone();
                    self.apktool_path = st.apktool_path.clone();
                    self.doctor = st;
                    if emu_changed && self.emulator_path.is_some() {
                        self.refresh_avds();
                    }
                }
                BgMsg::ServerRestarted(st) => {
                    self.restarting_server = false;
                    self.scrcpy_path = st.scrcpy_path.clone();
                    self.emulator_path = st.emulator_path.clone();
                    self.jadx_gui_path = st.jadx_gui_path.clone();
                    self.jadx_cli_path = st.jadx_cli_path.clone();
                    self.apktool_path = st.apktool_path.clone();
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
                BgMsg::DeviceDetailsDone(serial, res) => {
                    self.device_details_loading = false;
                    match res {
                        Ok(details) => {
                            if details.serial == serial {
                                self.device_details = Some(details);
                                self.device_details_error = None;
                            }
                        }
                        Err(e) => self.device_details_error = Some(e),
                    }
                }
                BgMsg::DeviceToolDone(res, should_refresh) => {
                    self.device_tool_busy = false;
                    self.device_tool_status = None;
                    if res.is_ok() {
                        if let Some(addr) = self.pending_wireless_connect.take() {
                            self.push_wireless_history(&addr);
                        }
                    } else {
                        self.pending_wireless_connect = None;
                    }
                    self.device_tool_result = Some(res);
                    if should_refresh {
                        self.refresh_devices();
                    }
                }
                BgMsg::WirelessScanDone(res) => {
                    self.wireless_scanning = false;
                    self.wireless_scan_done_once = true;
                    match res {
                        Ok(list) => self.wireless_discovered = list,
                        Err(e) => self.device_tool_result = Some(Err(e)),
                    }
                }
                BgMsg::AvdsDone(res) => {
                    self.avds_loading = false;
                    match res {
                        Ok(list) => self.avds = list,
                        Err(e) => self.device_tool_result = Some(Err(e)),
                    }
                }
                BgMsg::ScreenRecordDone(res) => {
                    self.screenrecord_active = false;
                    self.screenrecord_serial = None;
                    self.screenrecord_started_at = None;
                    self.device_tool_busy = false;
                    self.device_tool_result = Some(res);
                }
                BgMsg::InstallDone(res) => {
                    self.installing = false;
                    self.install_result = Some(res);
                }
                BgMsg::LocalApkInfoDone(res) => {
                    self.local_apk_inspecting = false;
                    self.local_apk_info = Some(res);
                }
                BgMsg::ApkContentsDone(res) => {
                    self.apk_contents_loading = false;
                    self.apk_contents = Some(res);
                }
                BgMsg::ReverseActionDone(res) => {
                    self.reverse_busy = false;
                    self.reverse_result = Some(res);
                }
                BgMsg::PulledForReverse(res) => {
                    self.reverse_busy = false;
                    match res {
                        Ok(path) => {
                            let s = path.display().to_string();
                            self.apk_path = s.clone();
                            self.local_apk_info = None;
                            self.reverse_result = Some(Ok(format!(
                                "APK diambil ke {} — siap di-reverse.",
                                s
                            )));
                            self.start_inspect_apk_contents();
                        }
                        Err(e) => self.reverse_result = Some(Err(e)),
                    }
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
                BgMsg::PackageInfoDone(res) => {
                    self.pkg_info_loading = false;
                    match res {
                        Ok(info) => self.selected_pkg_info = Some(info),
                        Err(e) => self.apps_action_result = Some(Err(e)),
                    }
                }
                BgMsg::PermissionUpdated(pkg, res) => {
                    match res {
                        Ok(()) => self.fetch_package_info(pkg),
                        Err(e) => self.apps_action_result = Some(Err(e)),
                    }
                }
                BgMsg::PortForwardsDone(res) => {
                    self.port_forwards_loading = false;
                    match res {
                        Ok(rules) => self.port_forwards = rules,
                        Err(e) => self.tools_result = Some(Err(e)),
                    }
                }
                BgMsg::ToolActionDone(res, should_refresh_ports) => {
                    self.tools_busy = false;
                    self.tools_result = Some(res);
                    if should_refresh_ports {
                        self.refresh_port_forwards();
                    }
                }
                BgMsg::FilesDone(res) => {
                    self.files_loading = false;
                    match res {
                        Ok(entries) => {
                            self.files_entries = entries;
                            self.files_error = None;
                        }
                        Err(e) => self.files_error = Some(e),
                    }
                }
                BgMsg::FileActionDone(res, should_refresh) => {
                    self.files_busy = false;
                    self.files_action_result = Some(res);
                    if should_refresh {
                        self.refresh_files();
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
                if self.log_all_processes {
                    format!("adb{} logcat -v threadtime", serial_flag)
                } else {
                    let app = if self.app_id.trim().is_empty() {
                        "<application-id>"
                    } else {
                        self.app_id.trim()
                    };
                    format!("rakit{} logs {}", serial_flag, app)
                }
            }
            Tab::Files => {
                format!(
                    "adb{} shell ls -la {}",
                    serial_flag,
                    self.files_path.trim()
                )
            }
            Tab::Tools => {
                if !self.deeplink_uri.trim().is_empty() {
                    format!(
                        "adb{} shell am start -W -a android.intent.action.VIEW -d \"{}\"",
                        serial_flag,
                        self.deeplink_uri.trim()
                    )
                } else {
                    format!(
                        "adb{} {} {} {}",
                        serial_flag,
                        self.port_direction.as_cmd(),
                        self.port_first.trim(),
                        self.port_second.trim()
                    )
                }
            }
            Tab::Doctor => "rakit doctor".to_string(),
            Tab::Help => "rakit --help".to_string(),
        }
    }

    pub(super) fn compile_log_regex(&mut self) -> Option<RegexMatcher> {
        let q = self.log_search.trim();
        if !self.log_use_regex || q.is_empty() {
            self.log_regex_error = None;
            return None;
        }
        match RegexMatcher::compile(q, true) {
            Ok(re) => {
                self.log_regex_error = None;
                Some(re)
            }
            Err(e) => {
                self.log_regex_error = Some(e);
                None
            }
        }
    }

    pub(super) fn log_matches_filter(&self, entry: &LogEntry, compiled: Option<&RegexMatcher>) -> bool {
        if self.log_crashes_only && !entry.is_crash {
            return false;
        }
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
        if self.log_use_regex {
            if let Some(re) = compiled {
                return re.is_match(&entry.text);
            }
            return true;
        }
        entry
            .text
            .to_ascii_lowercase()
            .contains(&q.to_ascii_lowercase())
    }

    fn ui_splash_overlay(&self, ctx: &egui::Context, alpha: f32) {
        let total = self
            .splash_until
            .saturating_duration_since(self.splash_started)
            .as_secs_f32()
            .max(0.1);
        let elapsed = self.splash_started.elapsed().as_secs_f32();
        let progress = (elapsed / total).clamp(0.0, 1.0);
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let bg = Color32::from_rgba_unmultiplied(BG_MAIN.r(), BG_MAIN.g(), BG_MAIN.b(), a);
        let card = Color32::from_rgba_unmultiplied(BG_CARD.r(), BG_CARD.g(), BG_CARD.b(), a);
        let pri = Color32::from_rgba_unmultiplied(TEXT_PRI.r(), TEXT_PRI.g(), TEXT_PRI.b(), a);
        let muted = Color32::from_rgba_unmultiplied(TEXT_MUTED.r(), TEXT_MUTED.g(), TEXT_MUTED.b(), a);
        let green = Color32::from_rgba_unmultiplied(GREEN.r(), GREEN.g(), GREEN.b(), a);
        let white_tint = Color32::from_rgba_unmultiplied(255, 255, 255, a);

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("rakit_splash_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.painter().rect_filled(screen, Rounding::ZERO, bg);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(screen), |ui| {
                    ui.vertical_centered(|ui| {
                        let avail_w = ui.available_width();
                        let avail_h = ui.available_height();

                        if let Some(tex) = &self.splash_texture {
                            let max_w = (avail_w * 0.86).min(860.0);
                            let max_h = (avail_h * 0.72).max(200.0);
                            let img_w = max_w.min(max_h * (16.0 / 9.0));
                            let img_h = img_w * (9.0 / 16.0);
                            let top_pad = ((avail_h - img_h - 64.0) * 0.5).max(16.0);
                            ui.add_space(top_pad);
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(Vec2::new(img_w, img_h))
                                    .rounding(Rounding::same(10.0))
                                    .tint(white_tint),
                            );
                            ui.add_space(16.0);
                        } else {
                            ui.add_space((avail_h * 0.35).max(40.0));
                            ui.label(RichText::new("rakit").strong().size(28.0).color(pri));
                            ui.add_space(16.0);
                        }

                        let bar_w = 280.0;
                        let bar_h = 5.0;
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, bar_h), egui::Sense::hover());
                        ui.painter().rect_filled(rect, Rounding::same(3.0), card);
                        let mut fill_rect = rect;
                        fill_rect.set_width(bar_w * progress);
                        ui.painter().rect_filled(fill_rect, Rounding::same(3.0), green);

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(t(
                                self.lang,
                                "Memeriksa ADB & memindai perangkat...",
                                "Checking ADB & scanning devices...",
                            ))
                            .monospace()
                            .size(11.5)
                            .color(muted),
                        );
                    });
                });
            });
    }

    fn ui_palette(&mut self, ctx: &egui::Context) {
        egui::Window::new("Perintah Cepat")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
            .fixed_size(Vec2::new(440.0, 250.0))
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
                        .hint_text(t(
                            self.lang,
                            "Ketik perintah... (Esc untuk tutup)",
                            "Type a command... (Esc to close)",
                        ))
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
                    (t(self.lang, "Berkas — jelajah file perangkat", "Files — browse device files"), 4),
                    (t(self.lang, "Alat — port forwarding & deep link", "Tools — port forwarding & deep link"), 5),
                    (t(self.lang, "Doctor — cek ADB & server", "Doctor — check ADB & server"), 6),
                    (t(self.lang, "Bantuan — kredit, lisensi & kontak", "Help — credits, license & contact"), 7),
                    (t(self.lang, "Muat ulang perangkat (adb devices -l)", "Refresh devices (adb devices -l)"), 8),
                ];

                for (label, id) in actions {
                    if !q.is_empty() && !label.to_ascii_lowercase().contains(&q) {
                        continue;
                    }
                    if ui.selectable_label(false, RichText::new(label).size(12.5)).clicked() {
                        match id {
                            0 => self.tab = Tab::Devices,
                            1 => {
                                self.tab = Tab::Install;
                                if self.apps.is_empty() && !self.apps_loading {
                                    self.refresh_apps();
                                }
                            }
                            2 => {
                                self.tab = Tab::Apps;
                                if self.apps.is_empty() && !self.apps_loading {
                                    self.refresh_apps();
                                }
                            }
                            3 => {
                                self.tab = Tab::Logcat;
                                if self.apps.is_empty() && !self.apps_loading {
                                    self.refresh_apps();
                                }
                            }
                            4 => {
                                self.tab = Tab::Files;
                                if self.files_entries.is_empty() && !self.files_loading {
                                    self.refresh_files();
                                }
                            }
                            5 => {
                                self.tab = Tab::Tools;
                                self.refresh_port_forwards();
                            }
                            6 => self.tab = Tab::Doctor,
                            7 => self.tab = Tab::Help,
                            8 => self.refresh_devices(),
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

impl eframe::App for RakitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_messages();

        let now = Instant::now();
        let fade_duration = Duration::from_millis(240);
        let fade_end = self.splash_until + fade_duration;
        let splash_alpha = if now < self.splash_until {
            1.0
        } else if now < fade_end {
            1.0 - (now.duration_since(self.splash_until).as_secs_f32()
                / fade_duration.as_secs_f32())
        } else {
            0.0
        };

        if self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.refresh_devices();
        }
        if splash_alpha > 0.0 {
            ctx.request_repaint();
        } else if self.screenrecord_active {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            ctx.request_repaint_after(Duration::from_secs(3));
        }

        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
            self.show_palette = !self.show_palette;
            self.palette_query.clear();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::R)) {
            match self.tab {
                Tab::Devices => self.refresh_devices(),
                Tab::Apps => self.refresh_apps(),
                Tab::Files => self.refresh_files(),
                Tab::Tools => self.refresh_port_forwards(),
                Tab::Doctor => self.refresh_doctor(),
                Tab::Install | Tab::Logcat | Tab::Help => {}
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::L)) && self.tab == Tab::Logcat {
            self.log_lines.clear();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S)) {
            if let Ok(dev) = select_device(&self.devices, self.selected_serial.as_deref(), "screenshot") {
                let serial = dev.serial.clone();
                if let Some(dest) = rfd::FileDialog::new()
                    .add_filter("PNG Image", &["png"])
                    .set_file_name(format!("screenshot-{}.png", serial))
                    .save_file()
                {
                    self.run_screenshot(serial, dest);
                    self.tab = Tab::Devices;
                }
            }
        }
        let tab_shortcut = ctx.input(|i| {
            if !i.modifiers.command {
                return None;
            }
            if i.key_pressed(Key::Num1) {
                Some(Tab::Devices)
            } else if i.key_pressed(Key::Num2) {
                Some(Tab::Install)
            } else if i.key_pressed(Key::Num3) {
                Some(Tab::Apps)
            } else if i.key_pressed(Key::Num4) {
                Some(Tab::Logcat)
            } else if i.key_pressed(Key::Num5) {
                Some(Tab::Files)
            } else if i.key_pressed(Key::Num6) {
                Some(Tab::Tools)
            } else if i.key_pressed(Key::Num7) {
                Some(Tab::Doctor)
            } else if i.key_pressed(Key::Num8) {
                Some(Tab::Help)
            } else if i.key_pressed(Key::Tab) {
                let order = [
                    Tab::Devices,
                    Tab::Install,
                    Tab::Apps,
                    Tab::Logcat,
                    Tab::Files,
                    Tab::Tools,
                    Tab::Doctor,
                    Tab::Help,
                ];
                let idx = order.iter().position(|&t| t == self.tab).unwrap_or(0);
                let next = if i.modifiers.shift {
                    (idx + order.len() - 1) % order.len()
                } else {
                    (idx + 1) % order.len()
                };
                Some(order[next])
            } else {
                None
            }
        });
        if let Some(target) = tab_shortcut {
            self.tab = target;
            if (target == Tab::Apps || target == Tab::Logcat || target == Tab::Install)
                && self.apps.is_empty()
                && !self.apps_loading
            {
                self.refresh_apps();
            } else if target == Tab::Files && self.files_entries.is_empty() && !self.files_loading {
                self.refresh_files();
            } else if target == Tab::Tools && self.port_forwards.is_empty() && !self.port_forwards_loading {
                self.refresh_port_forwards();
            }
        }

        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(path) = f.path {
                if self.tab == Tab::Files && path.is_file() {
                    self.run_push_file(path);
                    break;
                }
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

        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(14.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(Vec2::splat(20.0))
                                .rounding(Rounding::same(4.0)),
                        );
                    }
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
                        draw_status_dot(ui, dot_color);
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
                            t(self.lang, "Tersalin", "Copied")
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

        egui::SidePanel::left("sidebar")
            .exact_width(198.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(8.0, 12.0)),
            )
            .show(ctx, |ui| {
                let nav = [
                    (Tab::Devices, t(self.lang, "Perangkat", "Devices"), Some(self.devices.len()), "Ctrl+1"),
                    (Tab::Install, t(self.lang, "Pasang APK", "Install APK"), None, "Ctrl+2"),
                    (Tab::Apps, t(self.lang, "Aplikasi", "Apps"), None, "Ctrl+3"),
                    (Tab::Logcat, "Logcat", None, "Ctrl+4"),
                    (Tab::Files, t(self.lang, "Berkas", "Files"), None, "Ctrl+5"),
                    (Tab::Tools, t(self.lang, "Alat", "Tools"), None, "Ctrl+6"),
                    (Tab::Doctor, "Doctor", None, "Ctrl+7"),
                    (Tab::Help, t(self.lang, "Bantuan", "Help"), None, "Ctrl+8"),
                ];

                for (tab, label, badge, shortcut) in nav {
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
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(shortcut)
                                            .monospace()
                                            .size(10.5)
                                            .color(Color32::from_rgb(95, 104, 116)),
                                    );
                                    if let Some(count) = badge {
                                        ui.label(
                                            RichText::new(count.to_string())
                                                .monospace()
                                                .size(11.5)
                                                .color(TEXT_MUTED),
                                        );
                                    }
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_text(format!("{} ({})", label, shortcut));
                    if resp.clicked() {
                        self.tab = tab;
                        if (tab == Tab::Apps || tab == Tab::Logcat || tab == Tab::Install)
                            && self.apps.is_empty()
                            && !self.apps_loading
                        {
                            self.refresh_apps();
                        } else if tab == Tab::Files && self.files_entries.is_empty() && !self.files_loading {
                            self.refresh_files();
                        } else if tab == Tab::Tools && self.port_forwards.is_empty() && !self.port_forwards_loading {
                            self.refresh_port_forwards();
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
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Ctrl+R Refresh · Ctrl+S Shot\nCtrl+L Clear · Ctrl+Tab Switch")
                            .monospace()
                            .size(10.0)
                            .color(Color32::from_rgb(95, 104, 116)),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_MAIN).inner_margin(Margin::symmetric(24.0, 18.0)))
            .show(ctx, |ui| match self.tab {
                Tab::Devices => self.ui_devices(ui),
                Tab::Install => self.ui_install(ui),
                Tab::Apps => self.ui_apps(ui),
                Tab::Logcat => self.ui_logcat(ui),
                Tab::Files => self.ui_files(ui),
                Tab::Tools => self.ui_tools(ui),
                Tab::Doctor => self.ui_doctor(ui),
                Tab::Help => self.ui_help(ui),
            });

        if self.show_palette {
            self.ui_palette(ctx);
        }

        if splash_alpha > 0.0 {
            self.ui_splash_overlay(ctx, splash_alpha);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_logs();
        self.save_config();
    }
}

pub(super) fn draw_status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.8, color);
}

pub(super) fn draw_device_icon(ui: &mut egui::Ui, kind: DeviceFormFactor, color: Color32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
    let p = ui.painter();
    let stroke = Stroke::new(1.3_f32, color);
    let c = rect.center();

    match kind {
        DeviceFormFactor::Mobile => {
            let body = egui::Rect::from_center_size(c, Vec2::new(9.0, 14.5));
            p.rect_stroke(body, Rounding::same(2.0), stroke);
            p.line_segment(
                [
                    egui::pos2(c.x - 1.5, body.bottom() - 2.2),
                    egui::pos2(c.x + 1.5, body.bottom() - 2.2),
                ],
                stroke,
            );
        }
        DeviceFormFactor::Tablet => {
            let body = egui::Rect::from_center_size(c, Vec2::new(13.0, 15.0));
            p.rect_stroke(body, Rounding::same(2.0), stroke);
            p.circle_filled(egui::pos2(c.x, body.bottom() - 2.2), 1.0, color);
        }
        DeviceFormFactor::Tv => {
            let screen = egui::Rect::from_center_size(
                egui::pos2(c.x, c.y - 1.0),
                Vec2::new(15.5, 10.5),
            );
            p.rect_stroke(screen, Rounding::same(1.5), stroke);
            p.line_segment(
                [
                    egui::pos2(c.x - 4.0, screen.bottom() + 2.5),
                    egui::pos2(c.x + 4.0, screen.bottom() + 2.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    egui::pos2(c.x, screen.bottom()),
                    egui::pos2(c.x, screen.bottom() + 2.5),
                ],
                stroke,
            );
        }
        DeviceFormFactor::Watch => {
            let band_top = egui::Rect::from_center_size(
                egui::pos2(c.x, c.y - 5.5),
                Vec2::new(5.5, 3.0),
            );
            let band_bot = egui::Rect::from_center_size(
                egui::pos2(c.x, c.y + 5.5),
                Vec2::new(5.5, 3.0),
            );
            let face = egui::Rect::from_center_size(c, Vec2::new(9.5, 9.5));
            p.rect_stroke(band_top, Rounding::same(0.5), stroke);
            p.rect_stroke(band_bot, Rounding::same(0.5), stroke);
            p.rect_stroke(face, Rounding::same(2.5), stroke);
        }
        DeviceFormFactor::Emulator => {
            let screen = egui::Rect::from_center_size(
                egui::pos2(c.x, c.y - 1.5),
                Vec2::new(14.0, 10.0),
            );
            p.rect_stroke(screen, Rounding::same(1.5), stroke);
            p.line_segment(
                [
                    egui::pos2(c.x - 3.5, screen.bottom() + 2.8),
                    egui::pos2(c.x + 3.5, screen.bottom() + 2.8),
                ],
                stroke,
            );
            p.line_segment(
                [
                    egui::pos2(c.x, screen.bottom()),
                    egui::pos2(c.x, screen.bottom() + 2.8),
                ],
                stroke,
            );
        }
    }

    resp.on_hover_text(kind.label());
}

pub(super) fn level_toggle(ui: &mut egui::Ui, label: &str, active: &mut bool, color: Color32) {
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

pub(super) fn banner(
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
