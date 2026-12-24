use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::device::{parse_devices_output, Device};
use crate::error::RakitError;

pub const PLATFORM_TOOLS_PAGE_URL: &str =
    "https://developer.android.com/tools/releases/platform-tools";

pub fn platform_tools_download_url() -> &'static str {
    if cfg!(windows) {
        "https://dl.google.com/android/repository/platform-tools-latest-windows.zip"
    } else if cfg!(target_os = "macos") {
        "https://dl.google.com/android/repository/platform-tools-latest-darwin.zip"
    } else {
        "https://dl.google.com/android/repository/platform-tools-latest-linux.zip"
    }
}

fn adb_exe_name() -> &'static str {
    if cfg!(windows) {
        "adb.exe"
    } else {
        "adb"
    }
}

/// Mencari binary `adb` secara otomatis:
/// 1. Path kustom yang dipilih user (jika ada)
/// 2. Variabel lingkungan `RAKIT_ADB` / `ADB_PATH`
/// 3. `PATH` sistem
/// 4. `ANDROID_HOME` / `ANDROID_SDK_ROOT`
/// 5. Lokasi instalasi Android SDK / platform-tools umum sesuai OS
/// 6. Folder di sebelah executable `rakit`
pub fn find_adb(custom_path: Option<&Path>) -> Result<PathBuf, RakitError> {
    if let Some(p) = custom_path {
        if p.is_file() {
            return Ok(p.to_path_buf());
        }
    }

    for var in ["RAKIT_ADB", "ADB_PATH"] {
        if let Some(val) = env::var_os(var) {
            let p = PathBuf::from(val);
            if p.is_file() {
                return Ok(p);
            }
            let nested = p.join(adb_exe_name());
            if nested.is_file() {
                return Ok(nested);
            }
        }
    }

    if let Ok(in_path) = find_adb_in_path() {
        return Ok(in_path);
    }

    for cand in common_adb_candidates() {
        if cand.is_file() {
            return Ok(cand);
        }
    }

    Err(RakitError::AdbNotFound)
}

fn common_adb_candidates() -> Vec<PathBuf> {
    let exe = adb_exe_name();
    let mut cands = Vec::new();

    for sdk_var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(sdk_dir) = env::var_os(sdk_var) {
            cands.push(PathBuf::from(sdk_dir).join("platform-tools").join(exe));
        }
    }

    if cfg!(windows) {
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            cands.push(
                PathBuf::from(local)
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools")
                    .join(exe),
            );
        }
        if let Some(profile) = env::var_os("USERPROFILE") {
            let p = PathBuf::from(profile);
            cands.push(
                p.join("AppData")
                    .join("Local")
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools")
                    .join(exe),
            );
            cands.push(
                p.join("scoop")
                    .join("apps")
                    .join("adb")
                    .join("current")
                    .join("platform-tools")
                    .join(exe),
            );
            cands.push(p.join("scoop").join("shims").join(exe));
        }
        cands.push(PathBuf::from(r"C:\Android\platform-tools").join(exe));
        cands.push(PathBuf::from(r"C:\Android\Sdk\platform-tools").join(exe));
        cands.push(PathBuf::from(r"C:\platform-tools").join(exe));
        cands.push(PathBuf::from(r"C:\Laragon\bin\android\platform-tools").join(exe));
        cands.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin").join(exe));
    } else {
        if let Some(home) = env::var_os("HOME") {
            let h = PathBuf::from(home);
            cands.push(
                h.join("Library")
                    .join("Android")
                    .join("sdk")
                    .join("platform-tools")
                    .join(exe),
            );
            cands.push(
                h.join("Android")
                    .join("Sdk")
                    .join("platform-tools")
                    .join(exe),
            );
        }
        cands.push(PathBuf::from("/opt/android-sdk/platform-tools").join(exe));
        cands.push(PathBuf::from("/opt/homebrew/bin").join(exe));
        cands.push(PathBuf::from("/usr/local/bin").join(exe));
    }

    if let Ok(curr_exe) = env::current_exe() {
        if let Some(dir) = curr_exe.parent() {
            cands.push(dir.join(exe));
            cands.push(dir.join("platform-tools").join(exe));
        }
    }

    cands
}

/// Mencari binary `adb` di `PATH`.
pub fn find_adb_in_path() -> Result<PathBuf, RakitError> {
    let path_var = env::var_os("PATH").ok_or(RakitError::AdbNotFound)?;
    let exts: Vec<String> = if cfg!(windows) {
        env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.BAT;.CMD".to_string())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };

    for dir in env::split_paths(&path_var) {
        if cfg!(windows) {
            let direct = dir.join("adb.exe");
            if direct.is_file() {
                return Ok(direct);
            }
            for ext in &exts {
                let cand = dir.join(format!("adb{}", ext));
                if cand.is_file() {
                    return Ok(cand);
                }
            }
        } else {
            let cand = dir.join("adb");
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    Err(RakitError::AdbNotFound)
}

fn new_cmd(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn run_capture(adb: &Path, args: &[&str], context: &str) -> Result<String, RakitError> {
    let out = new_cmd(adb)
        .args(args)
        .output()
        .map_err(|e| RakitError::AdbExec(format!("adb {}", args.join(" ")), e))?;

    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        let detail = [stdout.trim(), stderr.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        return Err(RakitError::AdbCommandFailed {
            context: context.to_string(),
            detail: if detail.is_empty() {
                format!("exit code {:?}", out.status.code())
            } else {
                detail
            },
        });
    }
    Ok(stdout)
}

pub fn adb_version(adb: &Path) -> Result<String, RakitError> {
    run_capture(adb, &["version"], "membaca versi ADB")
}

pub fn check_server_connection(adb: &Path) -> Result<(), RakitError> {
    run_capture(adb, &["start-server"], "menghubungkan ke server ADB")?;
    Ok(())
}

pub fn restart_server(adb: &Path) -> Result<(), RakitError> {
    let _ = new_cmd(adb).arg("kill-server").output();
    run_capture(adb, &["start-server"], "memulai ulang server ADB")?;
    Ok(())
}

pub fn wireless_pair(adb: &Path, addr: &str, code: &str) -> Result<String, RakitError> {
    let out = run_capture(adb, &["pair", addr, code], &format!("pairing ke {}", addr))?;
    let trimmed = out.trim().to_string();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("failed") || lower.contains("unable") || lower.contains("error") {
        return Err(RakitError::AdbCommandFailed {
            context: format!("pairing ke {}", addr),
            detail: trimmed,
        });
    }
    Ok(trimmed)
}

pub fn wireless_connect(adb: &Path, addr: &str) -> Result<String, RakitError> {
    if let Ok(sock_addr) = addr.trim().parse::<std::net::SocketAddr>() {
        if std::net::TcpStream::connect_timeout(&sock_addr, std::time::Duration::from_secs(2))
            .is_err()
        {
            return Err(RakitError::AdbCommandFailed {
                context: format!("menyambungkan ke {}", addr),
                detail: format!(
                    "Tidak dapat menjangkau {} (port tertutup atau Wireless Debugging dimatikan).",
                    addr
                ),
            });
        }
    }
    let out = run_capture(adb, &["connect", addr], &format!("menyambungkan ke {}", addr))?;
    let trimmed = out.trim().to_string();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("cannot connect") || lower.contains("failed to connect") || lower.contains("unable to connect") {
        return Err(RakitError::AdbCommandFailed {
            context: format!("menyambungkan ke {}", addr),
            detail: trimmed,
        });
    }
    Ok(trimmed)
}

pub fn wireless_disconnect(adb: &Path, addr: Option<&str>) -> Result<String, RakitError> {
    let out = match addr {
        Some(a) => run_capture(adb, &["disconnect", a], &format!("memutus {}", a))?,
        None => run_capture(adb, &["disconnect"], "memutus semua perangkat wireless")?,
    };
    Ok(out.trim().to_string())
}

pub fn take_screenshot(adb: &Path, serial: &str, dest: &Path) -> Result<(), RakitError> {
    let out = new_cmd(adb)
        .args(["-s", serial, "exec-out", "screencap", "-p"])
        .output()
        .map_err(|e| RakitError::AdbExec("adb exec-out screencap -p".to_string(), e))?;

    if !out.status.success() || out.stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(RakitError::AdbCommandFailed {
            context: format!("mengambil screenshot dari {}", serial),
            detail: if stderr.is_empty() {
                "Keluaran screenshot kosong.".to_string()
            } else {
                stderr
            },
        });
    }

    std::fs::write(dest, &out.stdout).map_err(|e| RakitError::AdbCommandFailed {
        context: format!("menyimpan screenshot ke {}", dest.display()),
        detail: e.to_string(),
    })?;
    Ok(())
}

pub fn list_devices(adb: &Path) -> Result<Vec<Device>, RakitError> {
    let out = run_capture(adb, &["devices", "-l"], "mengambil daftar perangkat")?;
    Ok(parse_devices_output(&out))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InstallOptions {
    pub allow_downgrade: bool,
    pub grant_permissions: bool,
}

pub fn build_install_args(serial: &str, apk_str: &str, opts: InstallOptions) -> Vec<String> {
    let mut args = vec![
        "-s".to_string(),
        serial.to_string(),
        "install".to_string(),
        "-r".to_string(),
    ];
    if opts.allow_downgrade {
        args.push("-d".to_string());
    }
    if opts.grant_permissions {
        args.push("-g".to_string());
    }
    args.push(apk_str.to_string());
    args
}

pub fn install_apk_with_options(
    adb: &Path,
    serial: &str,
    apk: &Path,
    opts: InstallOptions,
) -> Result<String, RakitError> {
    let apk_str = apk.to_string_lossy();
    let args = build_install_args(serial, apk_str.as_ref(), opts);
    let out = new_cmd(adb)
        .args(&args)
        .output()
        .map_err(|e| RakitError::AdbExec("adb install".to_string(), e))?;

    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let trimmed = combined.trim().to_string();

    if !out.status.success() {
        if is_signature_mismatch(&trimmed) {
            return Err(RakitError::SignatureMismatch { reason: trimmed });
        }
        return Err(RakitError::AdbCommandFailed {
            context: format!("memasang {} ke {}", apk.display(), serial),
            detail: if trimmed.is_empty() {
                format!("exit code {:?}", out.status.code())
            } else {
                trimmed
            },
        });
    }

    Ok(trimmed)
}

pub fn is_signature_mismatch(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    lower.contains("install_failed_update_incompatible")
        || lower.contains("signatures do not match")
        || lower.contains("install_parse_failed_inconsistent_certificates")
}

pub fn check_logcat_pid_support(adb: &Path, serial: &str) -> Result<(), RakitError> {
    let pidof_check = new_cmd(adb)
        .args(["-s", serial, "shell", "command -v pidof"])
        .output()
        .map_err(|e| RakitError::AdbExec("adb shell command -v pidof".to_string(), e))?;
    if !pidof_check.status.success() || String::from_utf8_lossy(&pidof_check.stdout).trim().is_empty() {
        return Err(RakitError::UnsupportedDeviceLogcat {
            serial: serial.to_string(),
            detail: "Perintah `pidof` tidak tersedia di perangkat ini.".to_string(),
        });
    }

    let help_out = new_cmd(adb)
        .args(["-s", serial, "logcat", "--help"])
        .output()
        .map_err(|e| RakitError::AdbExec("adb logcat --help".to_string(), e))?;
    let help_text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&help_out.stdout),
        String::from_utf8_lossy(&help_out.stderr)
    );
    if !help_text.contains("--pid") {
        return Err(RakitError::UnsupportedDeviceLogcat {
            serial: serial.to_string(),
            detail: "Perangkat tidak mendukung flag `logcat --pid`.".to_string(),
        });
    }

    Ok(())
}

pub fn find_main_pid(adb: &Path, serial: &str, app_id: &str) -> Result<u32, RakitError> {
    let out = new_cmd(adb)
        .args(["-s", serial, "shell", "pidof", app_id])
        .output()
        .map_err(|e| RakitError::AdbExec("adb shell pidof".to_string(), e))?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let pid_opt = stdout
        .split_whitespace()
        .find_map(|tok| tok.parse::<u32>().ok());

    match pid_opt {
        Some(pid) if out.status.success() => Ok(pid),
        _ => Err(RakitError::AppNotRunning {
            app_id: app_id.to_string(),
            serial: serial.to_string(),
        }),
    }
}

pub fn stream_logcat(adb: &Path, serial: &str, pid: u32) -> Result<(), RakitError> {
    let pid_arg = format!("--pid={}", pid);
    let mut child = Command::new(adb)
        .args(["-s", serial, "logcat", &pid_arg])
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| RakitError::AdbExec("adb logcat".to_string(), e))?;

    let status = child
        .wait()
        .map_err(|e| RakitError::AdbExec("menunggu adb logcat".to_string(), e))?;

    if !status.success() {
        return Err(RakitError::AdbCommandFailed {
            context: format!("membaca logcat PID {} di {}", pid, serial),
            detail: format!("exit code {:?}", status.code()),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Verbose,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

/// Mendeteksi level logcat dari format `threadtime` (`MM-DD HH:MM:SS.mmm PID TID L Tag: msg`)
/// atau format `brief` (`L/Tag(PID): msg`).
pub fn parse_log_level(line: &str) -> Option<LogLevel> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with("---------") {
        return None;
    }

    // Format brief: E/Tag(...): ...
    if let Some(first) = trimmed.as_bytes().first() {
        if trimmed.as_bytes().get(1) == Some(&b'/') {
            return match first {
                b'V' => Some(LogLevel::Verbose),
                b'D' => Some(LogLevel::Debug),
                b'I' => Some(LogLevel::Info),
                b'W' => Some(LogLevel::Warn),
                b'E' => Some(LogLevel::Error),
                b'F' | b'A' => Some(LogLevel::Fatal),
                _ => None,
            };
        }
    }

    // Format threadtime: token ke-5 (index 4) biasanya satu huruf level V/D/I/W/E/F
    let level_tok = trimmed.split_whitespace().nth(4)?;
    if level_tok.len() == 1 {
        return match level_tok.as_bytes()[0] {
            b'V' => Some(LogLevel::Verbose),
            b'D' => Some(LogLevel::Debug),
            b'I' => Some(LogLevel::Info),
            b'W' => Some(LogLevel::Warn),
            b'E' => Some(LogLevel::Error),
            b'F' | b'A' => Some(LogLevel::Fatal),
            _ => None,
        };
    }

    None
}

pub fn parse_packages_output(output: &str) -> Vec<String> {
    let mut pkgs: Vec<String> = output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("package:"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    pkgs.sort();
    pkgs.dedup();
    pkgs
}

pub fn list_packages(
    adb: &Path,
    serial: &str,
    third_party_only: bool,
) -> Result<Vec<String>, RakitError> {
    let out = if third_party_only {
        run_capture(
            adb,
            &["-s", serial, "shell", "pm", "list", "packages", "-3"],
            "mengambil daftar aplikasi pihak ketiga",
        )?
    } else {
        run_capture(
            adb,
            &["-s", serial, "shell", "pm", "list", "packages"],
            "mengambil daftar semua aplikasi",
        )?
    };
    Ok(parse_packages_output(&out))
}

pub fn launch_app(adb: &Path, serial: &str, app_id: &str) -> Result<(), RakitError> {
    let out = run_capture(
        adb,
        &[
            "-s",
            serial,
            "shell",
            "monkey",
            "-p",
            app_id,
            "-c",
            "android.intent.category.LAUNCHER",
            "1",
        ],
        &format!("membuka {}", app_id),
    )?;
    if out.contains("No activities found") || out.contains("monkey aborted") {
        return Err(RakitError::AdbCommandFailed {
            context: format!("membuka {}", app_id),
            detail: out.trim().to_string(),
        });
    }
    Ok(())
}

pub fn force_stop_app(adb: &Path, serial: &str, app_id: &str) -> Result<(), RakitError> {
    run_capture(
        adb,
        &["-s", serial, "shell", "am", "force-stop", app_id],
        &format!("menghentikan {}", app_id),
    )?;
    Ok(())
}

pub fn clear_app_data(adb: &Path, serial: &str, app_id: &str) -> Result<(), RakitError> {
    let out = run_capture(
        adb,
        &["-s", serial, "shell", "pm", "clear", app_id],
        &format!("menghapus data {}", app_id),
    )?;
    if !out.to_ascii_lowercase().contains("success") {
        return Err(RakitError::AdbCommandFailed {
            context: format!("menghapus data {}", app_id),
            detail: out.trim().to_string(),
        });
    }
    Ok(())
}

pub fn uninstall_app(adb: &Path, serial: &str, app_id: &str) -> Result<String, RakitError> {
    let out = run_capture(
        adb,
        &["-s", serial, "uninstall", app_id],
        &format!("menghapus aplikasi {}", app_id),
    )?;
    Ok(out.trim().to_string())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceDetails {
    pub serial: String,
    pub model: String,
    pub manufacturer: String,
    pub android_version: String,
    pub sdk_version: String,
    pub abi: String,
    pub resolution: String,
    pub density: String,
    pub wifi_ip: Option<String>,
    pub battery_level: Option<String>,
}

pub fn parse_wm_size(output: &str) -> Option<String> {
    let mut physical = None;
    let mut override_size = None;
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Override size:") {
            override_size = Some(rest.trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("Physical size:") {
            physical = Some(rest.trim().to_string());
        }
    }
    override_size.or(physical)
}

pub fn parse_wm_density(output: &str) -> Option<String> {
    let mut physical = None;
    let mut override_density = None;
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Override density:") {
            override_density = Some(format!("{} dpi", rest.trim()));
        } else if let Some(rest) = trimmed.strip_prefix("Physical density:") {
            physical = Some(format!("{} dpi", rest.trim()));
        }
    }
    override_density.or(physical)
}

pub fn parse_wlan_ip(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("inet ") {
            if let Some(cidr) = rest.split_whitespace().next() {
                let ip = cidr.split('/').next().unwrap_or(cidr).trim();
                if !ip.is_empty() {
                    return Some(ip.to_string());
                }
            }
        };
    }
    None
}

pub fn parse_battery_level(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("level:") {
            let val = rest.trim();
            if !val.is_empty() {
                return Some(format!("{}%", val));
            }
        }
    }
    None
}

fn get_prop(adb: &Path, serial: &str, key: &str) -> String {
    run_capture(adb, &["-s", serial, "shell", "getprop", key], key)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn fetch_device_details(adb: &Path, serial: &str) -> Result<DeviceDetails, RakitError> {
    let model = get_prop(adb, serial, "ro.product.model");
    let manufacturer = get_prop(adb, serial, "ro.product.manufacturer");
    let android_version = get_prop(adb, serial, "ro.build.version.release");
    let sdk_version = get_prop(adb, serial, "ro.build.version.sdk");
    let abi = get_prop(adb, serial, "ro.product.cpu.abi");

    let resolution = run_capture(adb, &["-s", serial, "shell", "wm", "size"], "wm size")
        .ok()
        .and_then(|o| parse_wm_size(&o))
        .unwrap_or_else(|| "-".to_string());

    let density = run_capture(adb, &["-s", serial, "shell", "wm", "density"], "wm density")
        .ok()
        .and_then(|o| parse_wm_density(&o))
        .unwrap_or_else(|| "-".to_string());

    let wifi_ip = run_capture(
        adb,
        &["-s", serial, "shell", "ip", "-f", "inet", "addr", "show", "wlan0"],
        "wlan0 ip",
    )
    .ok()
    .and_then(|o| parse_wlan_ip(&o));

    let battery_level = run_capture(
        adb,
        &["-s", serial, "shell", "dumpsys", "battery"],
        "dumpsys battery",
    )
    .ok()
    .and_then(|o| parse_battery_level(&o));

    Ok(DeviceDetails {
        serial: serial.to_string(),
        model,
        manufacturer,
        android_version,
        sdk_version,
        abi,
        resolution,
        density,
        wifi_ip,
        battery_level,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardDirection {
    Reverse,
    Forward,
}

impl ForwardDirection {
    pub fn as_cmd(&self) -> &'static str {
        match self {
            ForwardDirection::Reverse => "reverse",
            ForwardDirection::Forward => "forward",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortForwardRule {
    pub direction: ForwardDirection,
    pub first: String,
    pub second: String,
}

pub fn parse_forward_list(output: &str, direction: ForwardDirection) -> Vec<PortForwardRule> {
    let mut rules = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 {
            rules.push(PortForwardRule {
                direction,
                first: parts[1].to_string(),
                second: parts[2].to_string(),
            });
        }
    }
    rules
}

pub fn list_port_forwards(adb: &Path, serial: &str) -> Result<Vec<PortForwardRule>, RakitError> {
    let rev_out = run_capture(
        adb,
        &["-s", serial, "reverse", "--list"],
        "membaca daftar adb reverse",
    )?;
    let fwd_out = run_capture(
        adb,
        &["-s", serial, "forward", "--list"],
        "membaca daftar adb forward",
    )?;

    let mut rules = parse_forward_list(&rev_out, ForwardDirection::Reverse);
    rules.extend(parse_forward_list(&fwd_out, ForwardDirection::Forward));
    Ok(rules)
}

pub fn add_port_forward(
    adb: &Path,
    serial: &str,
    direction: ForwardDirection,
    first: &str,
    second: &str,
) -> Result<(), RakitError> {
    let cmd = direction.as_cmd();
    run_capture(
        adb,
        &["-s", serial, cmd, first, second],
        &format!("menambah {} {} -> {}", cmd, first, second),
    )?;
    Ok(())
}

pub fn remove_port_forward(
    adb: &Path,
    serial: &str,
    direction: ForwardDirection,
    first: &str,
) -> Result<(), RakitError> {
    let cmd = direction.as_cmd();
    run_capture(
        adb,
        &["-s", serial, cmd, "--remove", first],
        &format!("menghapus {} {}", cmd, first),
    )?;
    Ok(())
}

pub fn remove_all_port_forwards(
    adb: &Path,
    serial: &str,
    direction: ForwardDirection,
) -> Result<(), RakitError> {
    let cmd = direction.as_cmd();
    run_capture(
        adb,
        &["-s", serial, cmd, "--remove-all"],
        &format!("menghapus semua {}", cmd),
    )?;
    Ok(())
}

pub fn send_deep_link(
    adb: &Path,
    serial: &str,
    uri: &str,
    package: Option<&str>,
) -> Result<String, RakitError> {
    let mut args = vec![
        "-s",
        serial,
        "shell",
        "am",
        "start",
        "-W",
        "-a",
        "android.intent.action.VIEW",
        "-d",
        uri,
    ];
    if let Some(pkg) = package.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(pkg);
    }
    let out = run_capture(adb, &args, &format!("mengirim deep link {}", uri))?;
    Ok(out.trim().to_string())
}

pub fn send_custom_intent(
    adb: &Path,
    serial: &str,
    action: &str,
    data_uri: Option<&str>,
    package: Option<&str>,
    component: Option<&str>,
) -> Result<String, RakitError> {
    let mut args = vec!["-s", serial, "shell", "am", "start", "-W"];
    let action_trimmed = action.trim();
    if !action_trimmed.is_empty() {
        args.push("-a");
        args.push(action_trimmed);
    }
    if let Some(uri) = data_uri.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-d");
        args.push(uri);
    }
    if let Some(comp) = component.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-n");
        args.push(comp);
    } else if let Some(pkg) = package.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(pkg);
    }
    let out = run_capture(adb, &args, "mengirim intent")?;
    Ok(out.trim().to_string())
}

pub fn start_screenrecord_process(
    adb: &Path,
    serial: &str,
    remote_path: &str,
    time_limit_secs: Option<u32>,
) -> Result<std::process::Child, RakitError> {
    let mut cmd = new_cmd(adb);
    cmd.args(["-s", serial, "shell", "screenrecord"]);
    if let Some(secs) = time_limit_secs {
        cmd.args(["--time-limit", &secs.to_string()]);
    }
    cmd.arg(remote_path);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.spawn()
        .map_err(|e| RakitError::AdbExec("adb shell screenrecord".to_string(), e))
}

pub fn stop_screenrecord_on_device(adb: &Path, serial: &str) {
    let _ = new_cmd(adb)
        .args(["-s", serial, "shell", "pkill", "-2", "screenrecord"])
        .output();
}

pub fn pull_and_remove_remote_file(
    adb: &Path,
    serial: &str,
    remote_path: &str,
    local_dest: &Path,
) -> Result<(), RakitError> {
    let dest_str = local_dest.to_string_lossy().to_string();
    run_capture(
        adb,
        &["-s", serial, "pull", remote_path, &dest_str],
        "mengunduh rekaman layar",
    )?;
    let _ = run_capture(
        adb,
        &["-s", serial, "shell", "rm", "-f", remote_path],
        "membersihkan file sementara rekaman",
    );
    Ok(())
}

pub fn is_crash_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("fatal exception")
        || lower.contains("androidruntime: fatal")
        || lower.contains("caused by:")
        || lower.contains("sigsegv")
        || lower.contains("sigabrt")
        || lower.contains("anr in ")
}

pub fn escape_adb_input_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            ' ' => out.push_str("%s"),
            '\\' | '"' | '\'' | '&' | '|' | ';' | '(' | ')' | '<' | '>' | '$' | '`' | '*'
            | '?' | '#' | '~' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

pub fn send_input_text(adb: &Path, serial: &str, text: &str) -> Result<(), RakitError> {
    let escaped = escape_adb_input_text(text);
    run_capture(
        adb,
        &["-s", serial, "shell", "input", "text", &escaped],
        "mengirim teks ke perangkat",
    )?;
    Ok(())
}

pub fn set_dark_mode(adb: &Path, serial: &str, enabled: bool) -> Result<(), RakitError> {
    let mode = if enabled { "yes" } else { "no" };
    run_capture(
        adb,
        &["-s", serial, "shell", "cmd", "uimode", "night", mode],
        "mengubah Dark Mode",
    )?;
    Ok(())
}

pub fn set_animation_scale(adb: &Path, serial: &str, scale: &str) -> Result<(), RakitError> {
    for key in [
        "window_animation_scale",
        "transition_animation_scale",
        "animator_duration_scale",
    ] {
        run_capture(
            adb,
            &["-s", serial, "shell", "settings", "put", "global", key, scale],
            &format!("mengatur {}", key),
        )?;
    }
    Ok(())
}

pub fn set_layout_bounds(adb: &Path, serial: &str, enabled: bool) -> Result<(), RakitError> {
    let val = if enabled { "true" } else { "false" };
    run_capture(
        adb,
        &["-s", serial, "shell", "setprop", "debug.layout", val],
        "mengatur debug.layout",
    )?;
    // Memicu sistem Android membaca ulang SystemProperties (SYSPROPS_TRANSACTION)
    let _ = run_capture(
        adb,
        &["-s", serial, "shell", "service", "call", "activity", "1599295570"],
        "menyegarkan layout bounds",
    );
    Ok(())
}

pub fn set_wifi_enabled(adb: &Path, serial: &str, enabled: bool) -> Result<(), RakitError> {
    let action = if enabled { "enable" } else { "disable" };
    run_capture(
        adb,
        &["-s", serial, "shell", "svc", "wifi", action],
        "mengubah status Wi-Fi",
    )?;
    Ok(())
}

pub fn find_scrcpy() -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    let exe_name = if cfg!(windows) { "scrcpy.exe" } else { "scrcpy" };
    for dir in env::split_paths(&path_var) {
        let cand = dir.join(exe_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

pub fn launch_scrcpy(scrcpy: &Path, serial: &str) -> Result<(), RakitError> {
    let mut cmd = Command::new(scrcpy);
    cmd.args(["-s", serial])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn()
        .map_err(|e| RakitError::AdbExec("scrcpy".to_string(), e))?;
    Ok(())
}

pub fn parse_pm_path(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("package:") {
            let p = rest.trim();
            if !p.is_empty() {
                return Some(p.to_string());
            }
        }
    }
    None
}

pub fn extract_app_apk(
    adb: &Path,
    serial: &str,
    app_id: &str,
    dest: &Path,
) -> Result<(), RakitError> {
    let out = run_capture(
        adb,
        &["-s", serial, "shell", "pm", "path", app_id],
        &format!("mencari path APK {}", app_id),
    )?;
    let remote_apk = parse_pm_path(&out).ok_or_else(|| RakitError::AdbCommandFailed {
        context: format!("mencari path APK {}", app_id),
        detail: format!("Path APK untuk '{}' tidak ditemukan:\n{}", app_id, out.trim()),
    })?;
    let dest_str = dest.to_string_lossy().to_string();
    run_capture(
        adb,
        &["-s", serial, "pull", &remote_apk, &dest_str],
        &format!("mengekstrak APK {}", app_id),
    )?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: String,
}

pub fn parse_ls_la(output: &str) -> Vec<RemoteFileEntry> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("total ") {
            continue;
        }
        let first = trimmed.chars().next().unwrap_or(' ');
        if !matches!(first, 'd' | '-' | 'l') {
            continue;
        }
        let is_dir = first == 'd' || first == 'l';
        // Format ls -la di Android (toybox): perms links owner group size date time name...
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 8 {
            continue;
        }
        let size = if is_dir {
            "-".to_string()
        } else {
            parts[4].to_string()
        };
        let raw_name = parts[7..].join(" ");
        let name = if first == 'l' {
            raw_name
                .split(" -> ")
                .next()
                .unwrap_or(&raw_name)
                .to_string()
        } else {
            raw_name
        };
        if name == "." || name == ".." || name.is_empty() {
            continue;
        }
        let entry = RemoteFileEntry { name, is_dir, size };
        if is_dir {
            dirs.push(entry);
        } else {
            files.push(entry);
        }
    }
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    dirs.extend(files);
    dirs
}

pub fn parse_run_as_path(raw: &str) -> Option<(&str, &str)> {
    let rest = raw.trim().strip_prefix("run-as:")?;
    if let Some((pkg, sub)) = rest.split_once(':') {
        let pkg = pkg.trim();
        let sub = sub.trim();
        if pkg.is_empty() {
            return None;
        }
        Some((pkg, if sub.is_empty() { "." } else { sub }))
    } else {
        let pkg = rest.trim();
        if pkg.is_empty() {
            None
        } else {
            Some((pkg, "."))
        }
    }
}

pub fn list_remote_files(
    adb: &Path,
    serial: &str,
    remote_dir: &str,
) -> Result<Vec<RemoteFileEntry>, RakitError> {
    let out = if let Some((pkg, sub)) = parse_run_as_path(remote_dir) {
        run_capture(
            adb,
            &["-s", serial, "shell", "run-as", pkg, "ls", "-la", sub],
            &format!("membaca direktori app {} ({})", pkg, sub),
        )?
    } else {
        run_capture(
            adb,
            &["-s", serial, "shell", "ls", "-la", remote_dir],
            &format!("membaca direktori {}", remote_dir),
        )?
    };
    Ok(parse_ls_la(&out))
}

pub fn push_file(
    adb: &Path,
    serial: &str,
    local_path: &Path,
    remote_dest: &str,
) -> Result<(), RakitError> {
    let local_str = local_path.to_string_lossy().to_string();
    run_capture(
        adb,
        &["-s", serial, "push", &local_str, remote_dest],
        &format!("mengunggah {} ke {}", local_path.display(), remote_dest),
    )?;
    Ok(())
}

pub fn pull_file(
    adb: &Path,
    serial: &str,
    remote_path: &str,
    local_dest: &Path,
) -> Result<(), RakitError> {
    if let Some((pkg, sub)) = parse_run_as_path(remote_path) {
        let out = new_cmd(adb)
            .args(["-s", serial, "exec-out", "run-as", pkg, "cat", sub])
            .output()
            .map_err(|e| RakitError::AdbExec("adb exec-out run-as cat".to_string(), e))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(RakitError::AdbCommandFailed {
                context: format!("mengunduh {} ({})", sub, pkg),
                detail: stderr,
            });
        }
        std::fs::write(local_dest, &out.stdout).map_err(|e| RakitError::AdbCommandFailed {
            context: format!("menyimpan {}", local_dest.display()),
            detail: e.to_string(),
        })?;
        return Ok(());
    }

    let dest_str = local_dest.to_string_lossy().to_string();
    run_capture(
        adb,
        &["-s", serial, "pull", remote_path, &dest_str],
        &format!("mengunduh {}", remote_path),
    )?;
    Ok(())
}

pub fn remove_remote_path(
    adb: &Path,
    serial: &str,
    remote_path: &str,
    is_dir: bool,
) -> Result<(), RakitError> {
    if let Some((pkg, sub)) = parse_run_as_path(remote_path) {
        let flag = if is_dir { "-rf" } else { "-f" };
        run_capture(
            adb,
            &["-s", serial, "shell", "run-as", pkg, "rm", flag, sub],
            &format!("menghapus {} ({})", sub, pkg),
        )?;
        return Ok(());
    }

    let mut args = vec!["-s", serial, "shell", "rm"];
    if is_dir {
        args.push("-rf");
    } else {
        args.push("-f");
    }
    args.push(remote_path);
    run_capture(adb, &args, &format!("menghapus {}", remote_path))?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPermission {
    pub name: String,
    pub granted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageInfo {
    pub package_name: String,
    pub version_name: String,
    pub version_code: String,
    pub target_sdk: String,
    pub permissions: Vec<AppPermission>,
}

pub fn parse_dumpsys_package(package_name: &str, output: &str) -> PackageInfo {
    let mut info = PackageInfo {
        package_name: package_name.to_string(),
        ..Default::default()
    };
    let mut in_runtime_perms = false;

    for raw in output.lines() {
        let trimmed = raw.trim();
        if info.version_code.is_empty() {
            if let Some(rest) = trimmed.strip_prefix("versionCode=") {
                info.version_code = rest.split_whitespace().next().unwrap_or("").to_string();
            }
        }
        if info.target_sdk.is_empty() {
            if let Some(idx) = trimmed.find("targetSdk=") {
                let rest = &trimmed[idx + "targetSdk=".len()..];
                info.target_sdk = rest.split_whitespace().next().unwrap_or("").to_string();
            }
        }
        if info.version_name.is_empty() {
            if let Some(rest) = trimmed.strip_prefix("versionName=") {
                info.version_name = rest.trim().to_string();
            }
        }

        if trimmed.starts_with("runtime permissions:") {
            in_runtime_perms = true;
            continue;
        }
        if in_runtime_perms {
            if let Some((perm, rest)) = trimmed.split_once(':') {
                if perm.contains('.') {
                    let granted = rest.contains("granted=true");
                    if !info.permissions.iter().any(|p| p.name == perm) {
                        info.permissions.push(AppPermission {
                            name: perm.trim().to_string(),
                            granted,
                        });
                    }
                    continue;
                }
            }
            if !trimmed.is_empty() && !trimmed.contains("granted=") {
                in_runtime_perms = false;
            }
        }
    }

    info.permissions.sort_by(|a, b| a.name.cmp(&b.name));
    info
}

pub fn fetch_package_info(
    adb: &Path,
    serial: &str,
    app_id: &str,
) -> Result<PackageInfo, RakitError> {
    let out = run_capture(
        adb,
        &["-s", serial, "shell", "dumpsys", "package", app_id],
        &format!("membaca info paket {}", app_id),
    )?;
    Ok(parse_dumpsys_package(app_id, &out))
}

pub fn set_app_permission(
    adb: &Path,
    serial: &str,
    app_id: &str,
    permission: &str,
    grant: bool,
) -> Result<(), RakitError> {
    let sub = if grant { "grant" } else { "revoke" };
    run_capture(
        adb,
        &["-s", serial, "shell", "pm", sub, app_id, permission],
        &format!("{} izin {} pada {}", sub, permission, app_id),
    )?;
    Ok(())
}

pub fn install_multiple_apks(
    adb: &Path,
    serial: &str,
    apks: &[PathBuf],
    opts: InstallOptions,
) -> Result<String, RakitError> {
    let mut args = vec![
        "-s".to_string(),
        serial.to_string(),
        "install-multiple".to_string(),
        "-r".to_string(),
    ];
    if opts.allow_downgrade {
        args.push("-d".to_string());
    }
    if opts.grant_permissions {
        args.push("-g".to_string());
    }
    for p in apks {
        args.push(p.to_string_lossy().to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = new_cmd(adb)
        .args(&arg_refs)
        .output()
        .map_err(|e| RakitError::AdbExec("adb install-multiple".to_string(), e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let combined = [stdout.trim(), stderr.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if is_signature_mismatch(&combined) {
        return Err(RakitError::SignatureMismatch { reason: combined });
    }
    if !out.status.success() {
        return Err(RakitError::AdbCommandFailed {
            context: "memasang split APKs".to_string(),
            detail: combined,
        });
    }
    Ok(combined)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalApkInfo {
    pub package_name: String,
    pub version_code: String,
    pub version_name: String,
    pub min_sdk: String,
    pub target_sdk: String,
}

fn extract_quoted_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("{}='", key);
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('\'')?;
    Some(rest[..end].to_string())
}

pub fn parse_aapt2_badging(output: &str) -> Option<LocalApkInfo> {
    let mut info = LocalApkInfo::default();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("package:") {
            info.package_name = extract_quoted_field(trimmed, "name").unwrap_or_default();
            info.version_code = extract_quoted_field(trimmed, "versionCode").unwrap_or_default();
            info.version_name = extract_quoted_field(trimmed, "versionName").unwrap_or_default();
        } else if trimmed.starts_with("sdkVersion:") {
            info.min_sdk = extract_quoted_field(trimmed, "sdkVersion")
                .or_else(|| {
                    trimmed
                        .strip_prefix("sdkVersion:")
                        .map(|s| s.trim().trim_matches('\'').to_string())
                })
                .unwrap_or_default();
        } else if trimmed.starts_with("targetSdkVersion:") {
            info.target_sdk = trimmed
                .strip_prefix("targetSdkVersion:")
                .map(|s| s.trim().trim_matches('\'').to_string())
                .unwrap_or_default();
        }
    }
    if info.package_name.is_empty() {
        None
    } else {
        Some(info)
    }
}

pub fn find_aapt2(adb: Option<&Path>) -> Option<PathBuf> {
    let exe = if cfg!(windows) { "aapt2.exe" } else { "aapt2" };
    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let cand = dir.join(exe);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    let mut sdk_roots = Vec::new();
    if let Some(adb_path) = adb {
        if let Some(sdk) = adb_path.parent().and_then(|p| p.parent()) {
            sdk_roots.push(sdk.to_path_buf());
        }
    }
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(v) = env::var_os(var) {
            sdk_roots.push(PathBuf::from(v));
        }
    }
    for root in sdk_roots {
        let bt = root.join("build-tools");
        if let Ok(entries) = std::fs::read_dir(bt) {
            let mut dirs: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for d in dirs.into_iter().rev() {
                let cand = d.join(exe);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        };
    }
    None
}

pub fn inspect_local_apk(aapt2: &Path, apk: &Path) -> Result<LocalApkInfo, RakitError> {
    let apk_str = apk.to_string_lossy().to_string();
    let out = run_capture(
        aapt2,
        &["dump", "badging", &apk_str],
        "memeriksa metadata APK (aapt2)",
    )?;
    parse_aapt2_badging(&out).ok_or_else(|| RakitError::AdbCommandFailed {
        context: "memeriksa metadata APK".to_string(),
        detail: "Tidak dapat membaca informasi package dari output aapt2.".to_string(),
    })
}

pub fn set_battery_level(adb: &Path, serial: &str, level: u8) -> Result<(), RakitError> {
    let clamped = level.min(100).to_string();
    run_capture(
        adb,
        &["-s", serial, "shell", "dumpsys", "battery", "set", "level", &clamped],
        "mengatur level baterai simulasi",
    )?;
    Ok(())
}

pub fn set_battery_unplug(adb: &Path, serial: &str) -> Result<(), RakitError> {
    run_capture(
        adb,
        &["-s", serial, "shell", "dumpsys", "battery", "unplug"],
        "mengatur status baterai unplug",
    )?;
    Ok(())
}

pub fn reset_battery(adb: &Path, serial: &str) -> Result<(), RakitError> {
    run_capture(
        adb,
        &["-s", serial, "shell", "dumpsys", "battery", "reset"],
        "mereset simulasi baterai",
    )?;
    Ok(())
}

pub fn set_mobile_data_enabled(adb: &Path, serial: &str, enabled: bool) -> Result<(), RakitError> {
    let action = if enabled { "enable" } else { "disable" };
    run_capture(
        adb,
        &["-s", serial, "shell", "svc", "data", action],
        "mengubah status Mobile Data",
    )?;
    Ok(())
}

pub fn create_bugreport(adb: &Path, serial: &str, dest: &Path) -> Result<(), RakitError> {
    let dest_str = dest.to_string_lossy().to_string();
    run_capture(
        adb,
        &["-s", serial, "bugreport", &dest_str],
        "membuat bugreport",
    )?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdnsServiceKind {
    Connect,
    Pairing,
    Tcp5555,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredWirelessDevice {
    pub name: String,
    pub addr: String,
    pub kind: MdnsServiceKind,
}

pub fn parse_mdns_services(output: &str) -> Vec<DiscoveredWirelessDevice> {
    let mut found = Vec::new();
    for raw in output.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("List of discovered")
            || trimmed.starts_with('*')
        {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let name = parts[0].to_string();
        let svc = parts[1];
        let addr = parts[2].to_string();
        let kind = if svc.contains("_adb-tls-pairing") {
            MdnsServiceKind::Pairing
        } else if svc.contains("_adb-tls-connect") || svc.contains("_adb._tcp") {
            MdnsServiceKind::Connect
        } else {
            continue;
        };
        if !found.iter().any(|d: &DiscoveredWirelessDevice| d.addr == addr) {
            found.push(DiscoveredWirelessDevice { name, addr, kind });
        }
    }
    found
}

fn detect_local_ipv4() -> Option<std::net::Ipv4Addr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    match sock.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(v4) => Some(v4),
        _ => None,
    }
}

fn encode_dns_name(name: &str, out: &mut Vec<u8>) {
    for label in name.split('.').filter(|s| !s.is_empty()) {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
}

fn build_mdns_query_packet() -> Vec<u8> {
    let mut pkt = Vec::with_capacity(96);
    // Header: ID=0, Flags=0, QDCOUNT=2, ANCOUNT=0, NSCOUNT=0, ARCOUNT=0
    pkt.extend_from_slice(&[0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0]);
    for svc in ["_adb-tls-connect._tcp.local", "_adb-tls-pairing._tcp.local"] {
        encode_dns_name(svc, &mut pkt);
        pkt.extend_from_slice(&[0, 12, 0x80, 0x01]); // QTYPE=PTR(12), QCLASS=IN + QU bit (unicast reply)
    }
    pkt
}

fn read_dns_name(pkt: &[u8], mut offset: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut jumped = false;
    let mut end_offset = 0usize;
    let mut hops = 0usize;

    loop {
        if offset >= pkt.len() || hops > 16 {
            return None;
        }
        let len = pkt[offset];
        if len == 0 {
            if !jumped {
                end_offset = offset + 1;
            }
            break;
        }
        if (len & 0xC0) == 0xC0 {
            if offset + 1 >= pkt.len() {
                return None;
            }
            if !jumped {
                end_offset = offset + 2;
            }
            let ptr = (((len & 0x3F) as usize) << 8) | (pkt[offset + 1] as usize);
            offset = ptr;
            jumped = true;
            hops += 1;
            continue;
        }
        let l = len as usize;
        offset += 1;
        if offset + l > pkt.len() {
            return None;
        }
        labels.push(String::from_utf8_lossy(&pkt[offset..offset + l]).to_string());
        offset += l;
    }

    Some((labels.join("."), end_offset))
}

pub fn parse_mdns_response_packet_with_fallback(
    pkt: &[u8],
    fallback_ip: Option<std::net::Ipv4Addr>,
) -> Vec<DiscoveredWirelessDevice> {
    if pkt.len() < 12 {
        return Vec::new();
    }
    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]) as usize;
    let ancount = u16::from_be_bytes([pkt[6], pkt[7]]) as usize;
    let nscount = u16::from_be_bytes([pkt[8], pkt[9]]) as usize;
    let arcount = u16::from_be_bytes([pkt[10], pkt[11]]) as usize;

    let mut pos = 12usize;
    for _ in 0..qdcount {
        let Some((_, next)) = read_dns_name(pkt, pos) else {
            return Vec::new();
        };
        pos = next + 4;
        if pos > pkt.len() {
            return Vec::new();
        }
    }

    let mut a_records: Vec<(String, std::net::Ipv4Addr)> = Vec::new();
    let mut srv_records: Vec<(String, u16, String)> = Vec::new();

    for _ in 0..(ancount + nscount + arcount) {
        let Some((name, next)) = read_dns_name(pkt, pos) else {
            break;
        };
        if next + 10 > pkt.len() {
            break;
        }
        let rtype = u16::from_be_bytes([pkt[next], pkt[next + 1]]);
        let rdlength = u16::from_be_bytes([pkt[next + 8], pkt[next + 9]]) as usize;
        let rdata_start = next + 10;
        let rdata_end = rdata_start + rdlength;
        if rdata_end > pkt.len() {
            break;
        }

        if rtype == 1 && rdlength == 4 {
            let ip = std::net::Ipv4Addr::new(
                pkt[rdata_start],
                pkt[rdata_start + 1],
                pkt[rdata_start + 2],
                pkt[rdata_start + 3],
            );
            a_records.push((name.to_ascii_lowercase(), ip));
        } else if rtype == 33 && rdlength >= 7 {
            let port = u16::from_be_bytes([pkt[rdata_start + 4], pkt[rdata_start + 5]]);
            if let Some((target, _)) = read_dns_name(pkt, rdata_start + 6) {
                srv_records.push((name, port, target.to_ascii_lowercase()));
            }
        }
        pos = rdata_end;
    }

    let mut out = Vec::new();
    for (svc_name, port, target) in srv_records {
        let kind = if svc_name.contains("_adb-tls-pairing") {
            MdnsServiceKind::Pairing
        } else if svc_name.contains("_adb-tls-connect") || svc_name.contains("_adb._tcp") {
            MdnsServiceKind::Connect
        } else {
            continue;
        };

        let ip_opt = a_records
            .iter()
            .find(|(host, _)| host == &target)
            .map(|(_, ip)| *ip)
            .or(fallback_ip);
        if let Some(ip) = ip_opt {
            if ip.octets()[0..3] == [192, 0, 2] {
                continue;
            }
            let short_name = svc_name.split('.').next().unwrap_or(&svc_name).to_string();
            let addr = format!("{}:{}", ip, port);
            if !out.iter().any(|d: &DiscoveredWirelessDevice| d.addr == addr) {
                out.push(DiscoveredWirelessDevice {
                    name: short_name,
                    addr,
                    kind,
                });
            }
        }
    }
    out
}

fn query_mdns_direct(local_ip: Option<std::net::Ipv4Addr>) -> Vec<DiscoveredWirelessDevice> {
    use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
    use std::time::{Duration, Instant};

    let bind_addr = match local_ip {
        Some(ip) => SocketAddr::from((ip, 0)),
        None => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
    };
    let Ok(sock) = UdpSocket::bind(bind_addr) else {
        return Vec::new();
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
    let _ = sock.set_multicast_ttl_v4(255);
    let mdns_addr = SocketAddr::from((Ipv4Addr::new(224, 0, 0, 251), 5353));
    let query = build_mdns_query_packet();
    let _ = sock.send_to(&query, mdns_addr);
    std::thread::sleep(Duration::from_millis(40));
    let _ = sock.send_to(&query, mdns_addr);

    let mut results = Vec::new();
    let mut buf = [0u8; 4096];
    let deadline = Instant::now() + Duration::from_millis(1100);
    while Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((n, src)) => {
                let fallback_ip = match src.ip() {
                    std::net::IpAddr::V4(v4) => Some(v4),
                    _ => None,
                };
                let parsed = parse_mdns_response_packet_with_fallback(&buf[..n], fallback_ip);
                for item in parsed {
                    if !results.iter().any(|r: &DiscoveredWirelessDevice| r.addr == item.addr) {
                        results.push(item);
                    }
                }
            }
            Err(_) => break,
        }
    }
    results
}

pub fn scan_wireless_devices(
    adb: &Path,
    known_addrs: &[String],
) -> Result<Vec<DiscoveredWirelessDevice>, RakitError> {
    let mut results = match run_capture(adb, &["mdns", "services"], "memindai mDNS ADB") {
        Ok(out) => parse_mdns_services(&out),
        Err(_) => Vec::new(),
    };

    let local_ip = detect_local_ipv4();
    for item in query_mdns_direct(local_ip) {
        if !results.iter().any(|r| r.addr == item.addr) {
            results.push(item);
        }
    }

    // Cek juga alamat yang pernah tersambung (berguna jika router memblokir multicast mDNS)
    for addr_str in known_addrs {
        let trimmed = addr_str.trim();
        if trimmed.is_empty() || results.iter().any(|r| r.addr == trimmed) {
            continue;
        }
        if let Ok(sock_addr) = trimmed.parse::<std::net::SocketAddr>() {
            if std::net::TcpStream::connect_timeout(&sock_addr, std::time::Duration::from_millis(220))
                .is_ok()
            {
                results.push(DiscoveredWirelessDevice {
                    name: "saved".to_string(),
                    addr: trimmed.to_string(),
                    kind: MdnsServiceKind::Connect,
                });
            }
        }
    }

    if let Some(v4) = local_ip {
        let [a, b, c, _] = v4.octets();
        use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
        use std::sync::{Arc, Mutex};
        use std::time::Duration;

        let found_5555 = Arc::new(Mutex::new(Vec::<String>::new()));
        let mut handles = Vec::new();
        for chunk_start in (1u8..=254).step_by(32) {
            let found_ref = Arc::clone(&found_5555);
            let h = std::thread::spawn(move || {
                let end = chunk_start.saturating_add(31).min(254);
                for d in chunk_start..=end {
                    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(a, b, c, d)), 5555);
                    if TcpStream::connect_timeout(&addr, Duration::from_millis(180)).is_ok() {
                        if let Ok(mut g) = found_ref.lock() {
                            g.push(addr.to_string());
                        }
                    }
                }
            });
            handles.push(h);
        }
        for h in handles {
            let _ = h.join();
        }
        if let Ok(addrs) = found_5555.lock() {
            for addr in addrs.iter() {
                if !results.iter().any(|r| &r.addr == addr) {
                    results.push(DiscoveredWirelessDevice {
                        name: "tcpip:5555".to_string(),
                        addr: addr.clone(),
                        kind: MdnsServiceKind::Tcp5555,
                    });
                }
            }
        };
    }

    Ok(results)
}

pub fn find_emulator(adb: Option<&Path>) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        "emulator.exe"
    } else {
        "emulator"
    };

    if let Some(adb_path) = adb {
        if let Some(sdk) = adb_path.parent().and_then(|p| p.parent()) {
            let cand = sdk.join("emulator").join(exe);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(v) = env::var_os(var) {
            let cand = PathBuf::from(v).join("emulator").join(exe);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let cand = dir.join(exe);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

pub fn parse_avds_output(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("INFO") && !l.starts_with("WARNING"))
        .map(str::to_string)
        .collect()
}

pub fn list_avds(emulator: &Path) -> Result<Vec<String>, RakitError> {
    let out = new_cmd(emulator)
        .args(["-list-avds"])
        .output()
        .map_err(|e| RakitError::AdbExec("emulator -list-avds".to_string(), e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(RakitError::AdbCommandFailed {
            context: "membaca daftar AVD".to_string(),
            detail: stderr,
        });
    }
    Ok(parse_avds_output(&String::from_utf8_lossy(&out.stdout)))
}

pub fn start_avd(emulator: &Path, avd_name: &str, cold_boot: bool) -> Result<(), RakitError> {
    let mut cmd = new_cmd(emulator);
    cmd.args(["-avd", avd_name]);
    if cold_boot {
        cmd.arg("-no-snapshot-load");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|e| RakitError::AdbExec(format!("emulator -avd {}", avd_name), e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        find_adb, is_crash_line, is_signature_mismatch, parse_battery_level, parse_forward_list,
        parse_log_level, parse_packages_output, parse_wlan_ip, parse_wm_density, parse_wm_size,
        platform_tools_download_url, ForwardDirection, LogLevel, PortForwardRule,
    };
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn detects_signature_mismatch_messages() {
        assert!(is_signature_mismatch(
            "adb: failed to install app.apk: Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package com.example signatures do not match previously installed version; ignoring!]"
        ));
        assert!(!is_signature_mismatch(
            "Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]"
        ));
    }

    #[test]
    fn find_adb_prefers_valid_custom_path() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rakit_test_adb_{}", nanos));
        fs::create_dir_all(&dir).unwrap();
        let fake_adb = dir.join("adb.exe");
        fs::write(&fake_adb, b"").unwrap();

        let found = find_adb(Some(&fake_adb)).unwrap();
        assert_eq!(found, fake_adb);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_url_points_to_official_google_zip() {
        let url = platform_tools_download_url();
        assert!(url.starts_with("https://dl.google.com/android/repository/platform-tools-latest-"));
        assert!(url.ends_with(".zip"));
    }

    #[test]
    fn parse_packages_extracts_and_sorts() {
        let raw = "\
package:com.zeta.app
package:com.alpha.app

package:com.alpha.app
";
        assert_eq!(
            parse_packages_output(raw),
            vec!["com.alpha.app".to_string(), "com.zeta.app".to_string()]
        );
    }

    #[test]
    fn parse_log_level_supports_threadtime_and_brief() {
        assert_eq!(
            parse_log_level("12-18 22:50:01.123  1234  1234 E AndroidRuntime: FATAL"),
            Some(LogLevel::Error)
        );
        assert_eq!(
            parse_log_level("12-18 22:50:01.123  1234  1234 W ActivityManager: Slow"),
            Some(LogLevel::Warn)
        );
        assert_eq!(
            parse_log_level("D/MyTag( 1234): hello"),
            Some(LogLevel::Debug)
        );
        assert_eq!(parse_log_level("--------- beginning of main"), None);
    }

    #[test]
    fn build_install_args_includes_optional_flags() {
        let args = super::build_install_args(
            "emulator-5554",
            "app.apk",
            super::InstallOptions {
                allow_downgrade: true,
                grant_permissions: true,
            },
        );
        assert_eq!(
            args,
            vec!["-s", "emulator-5554", "install", "-r", "-d", "-g", "app.apk"]
        );
    }

    #[test]
    fn parses_device_detail_outputs() {
        assert_eq!(
            parse_wm_size("Physical size: 1080x2400\nOverride size: 720x1600\n"),
            Some("720x1600".to_string())
        );
        assert_eq!(
            parse_wm_size("Physical size: 1080x2400\n"),
            Some("1080x2400".to_string())
        );
        assert_eq!(
            parse_wm_density("Physical density: 420\n"),
            Some("420 dpi".to_string())
        );
        assert_eq!(
            parse_wlan_ip("    inet 192.168.1.45/24 brd 192.168.1.255 scope global wlan0\n"),
            Some("192.168.1.45".to_string())
        );
        assert_eq!(
            parse_battery_level("  AC powered: false\n  level: 87\n  scale: 100\n"),
            Some("87%".to_string())
        );
    }

    #[test]
    fn parses_forward_and_reverse_lists() {
        let raw = "emulator-5554 tcp:8080 tcp:8080\nemulator-5554 tcp:3000 tcp:3000\n";
        let rules = parse_forward_list(raw, ForwardDirection::Reverse);
        assert_eq!(
            rules,
            vec![
                PortForwardRule {
                    direction: ForwardDirection::Reverse,
                    first: "tcp:8080".to_string(),
                    second: "tcp:8080".to_string(),
                },
                PortForwardRule {
                    direction: ForwardDirection::Reverse,
                    first: "tcp:3000".to_string(),
                    second: "tcp:3000".to_string(),
                },
            ]
        );
    }

    #[test]
    fn detects_crash_lines() {
        assert!(is_crash_line("04-12 10:00:00.123 123 123 E AndroidRuntime: FATAL EXCEPTION: main"));
        assert!(is_crash_line("Caused by: java.lang.NullPointerException"));
        assert!(is_crash_line("ANR in com.example.app"));
        assert!(!is_crash_line("04-12 10:00:00.123 123 123 I MyApp: started"));
    }

    #[test]
    fn escapes_adb_input_text_properly() {
        assert_eq!(
            super::escape_adb_input_text("hello world! & test=1"),
            r"hello%sworld!%s\&%stest=1"
        );
    }

    #[test]
    fn parses_pm_path_and_ls_la() {
        assert_eq!(
            super::parse_pm_path("package:/data/app/~~abc/com.example-1/base.apk\n"),
            Some("/data/app/~~abc/com.example-1/base.apk".to_string())
        );

        let ls_out = "\
total 16
drwxrwx--- 2 root everybody 4096 2026-12-19 10:00 .
drwxrwx--- 2 root everybody 4096 2026-12-19 10:00 ..
drwxrwx--- 2 root everybody 4096 2026-12-19 10:00 Download
-rw-rw---- 1 root everybody 1024 2026-12-19 10:05 notes.txt
";
        let entries = super::parse_ls_la(ls_out);
        assert_eq!(
            entries,
            vec![
                super::RemoteFileEntry {
                    name: "Download".to_string(),
                    is_dir: true,
                    size: "-".to_string(),
                },
                super::RemoteFileEntry {
                    name: "notes.txt".to_string(),
                    is_dir: false,
                    size: "1024".to_string(),
                },
            ]
        );
    }

    #[test]
    fn parses_dumpsys_package_and_aapt2_badging() {
        let dumpsys = "\
  Package [com.example.demo] (12345):
    versionCode=42 minSdk=24 targetSdk=34
    versionName=2.1.0
    runtime permissions:
      android.permission.CAMERA: granted=true, flags=[ USER_SET ]
      android.permission.ACCESS_FINE_LOCATION: granted=false, flags=[ USER_SET ]
";
        let pkg = super::parse_dumpsys_package("com.example.demo", dumpsys);
        assert_eq!(pkg.version_code, "42");
        assert_eq!(pkg.version_name, "2.1.0");
        assert_eq!(pkg.target_sdk, "34");
        assert_eq!(pkg.permissions.len(), 2);
        assert_eq!(pkg.permissions[0].name, "android.permission.ACCESS_FINE_LOCATION");
        assert!(!pkg.permissions[0].granted);
        assert_eq!(pkg.permissions[1].name, "android.permission.CAMERA");
        assert!(pkg.permissions[1].granted);

        let badging = "\
package: name='com.example.demo' versionCode='42' versionName='2.1.0' platformBuildVersionName='14'
sdkVersion:'24'
targetSdkVersion:'34'
";
        let local = super::parse_aapt2_badging(badging).unwrap();
        assert_eq!(local.package_name, "com.example.demo");
        assert_eq!(local.version_code, "42");
        assert_eq!(local.version_name, "2.1.0");
        assert_eq!(local.min_sdk, "24");
        assert_eq!(local.target_sdk, "34");
    }

    #[test]
    fn parses_mdns_services_output() {
        let raw = "\
List of discovered mdns services
adb-R58M123-xyz\t_adb-tls-connect._tcp.\t192.168.18.6:33457
adb-R58M123-xyz\t_adb-tls-pairing._tcp.\t192.168.18.6:37123
";
        let list = super::parse_mdns_services(raw);
        assert_eq!(
            list,
            vec![
                super::DiscoveredWirelessDevice {
                    name: "adb-R58M123-xyz".to_string(),
                    addr: "192.168.18.6:33457".to_string(),
                    kind: super::MdnsServiceKind::Connect,
                },
                super::DiscoveredWirelessDevice {
                    name: "adb-R58M123-xyz".to_string(),
                    addr: "192.168.18.6:37123".to_string(),
                    kind: super::MdnsServiceKind::Pairing,
                },
            ]
        );
    }

    #[test]
    fn parses_raw_mdns_response_packet() {
        let mut pkt = vec![0, 0, 0x84, 0, 0, 0, 0, 2, 0, 0, 0, 0];
        // RR 1: SRV for adb-phone._adb-tls-connect._tcp.local -> port 35865, target phone.local
        super::encode_dns_name("adb-phone._adb-tls-connect._tcp.local", &mut pkt);
        pkt.extend_from_slice(&[0, 33, 0, 1, 0, 0, 0, 120]); // SRV, IN, TTL 120
        let mut rdata = vec![0, 0, 0, 0, (35865 >> 8) as u8, (35865 & 0xFF) as u8];
        super::encode_dns_name("phone.local", &mut rdata);
        pkt.extend_from_slice(&[(rdata.len() >> 8) as u8, (rdata.len() & 0xFF) as u8]);
        pkt.extend_from_slice(&rdata);

        // RR 2: A record for phone.local -> 192.168.18.6
        super::encode_dns_name("phone.local", &mut pkt);
        pkt.extend_from_slice(&[0, 1, 0, 1, 0, 0, 0, 120, 0, 4, 192, 168, 18, 6]);

        let list = super::parse_mdns_response_packet_with_fallback(&pkt, None);
        assert_eq!(
            list,
            vec![super::DiscoveredWirelessDevice {
                name: "adb-phone".to_string(),
                addr: "192.168.18.6:35865".to_string(),
                kind: super::MdnsServiceKind::Connect,
            }]
        );
    }

    #[test]
    fn parses_avds_list_output() {
        let raw = "INFO    | Storing crashdata in: ...\nPixel_8_API_35\nMedium_Phone_API_34\n\n";
        assert_eq!(
            super::parse_avds_output(raw),
            vec!["Pixel_8_API_35".to_string(), "Medium_Phone_API_34".to_string()]
        );
    }

    #[test]
    fn parses_run_as_paths() {
        assert_eq!(
            super::parse_run_as_path("run-as:com.example.app:shared_prefs"),
            Some(("com.example.app", "shared_prefs"))
        );
        assert_eq!(
            super::parse_run_as_path("run-as:com.example.app"),
            Some(("com.example.app", "."))
        );
        assert_eq!(super::parse_run_as_path("/sdcard/Download"), None);
    }
}
