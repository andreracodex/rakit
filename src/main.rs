#![cfg_attr(windows, windows_subsystem = "windows")]

mod adb;
mod config;
mod device;
mod error;
mod pattern;
mod reverse;
mod ui;

use std::path::PathBuf;
use std::process;

use clap::{Parser, Subcommand};

use crate::device::{format_device_list, select_device};
use crate::error::RakitError;

#[derive(Parser)]
#[command(
    name = "rakit",
    version,
    about = "CLI sederhana untuk memilih perangkat Android, memasang APK, dan membaca log aplikasi via ADB."
)]
struct Cli {
    /// Nomor seri perangkat target (wajib jika lebih dari satu perangkat terhubung)
    #[arg(long, short = 's', global = true, value_name = "SERIAL")]
    serial: Option<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Periksa ketersediaan ADB di PATH, versi, dan koneksi ke server ADB
    Doctor,

    /// Tampilkan daftar perangkat Android yang terhubung
    Devices,

    /// Tampilkan daftar aplikasi terpasang di perangkat
    Apps {
        /// Sertakan aplikasi sistem (default: hanya aplikasi pihak ketiga / -3)
        #[arg(long)]
        all: bool,
    },

    /// Pasang atau perbarui berkas APK sambil mempertahankan data aplikasi
    Install {
        /// Path ke berkas .apk lokal
        #[arg(value_name = "FILE.APK")]
        apk: PathBuf,

        /// Izinkan pemasangan versi lebih lama (-d)
        #[arg(long, short = 'd')]
        downgrade: bool,

        /// Berikan semua izin runtime otomatis (-g)
        #[arg(long, short = 'g')]
        grant_permissions: bool,
    },

    /// Alirkan log aplikasi (logcat) berdasarkan application-id
    Logs {
        /// Application ID (package name), contoh: com.example.app
        #[arg(value_name = "APPLICATION_ID")]
        application_id: String,
    },

    /// Pairing perangkat Wireless Debugging (Android 11+)
    Pair {
        /// Alamat IP:Port pairing (contoh: 192.168.1.10:37123)
        addr: String,
        /// Kode pairing 6 digit
        code: String,
    },

    /// Sambungkan ke perangkat via Wireless ADB (TCP/IP)
    Connect {
        /// Alamat IP:Port perangkat (contoh: 192.168.1.10:5555)
        addr: String,
    },

    /// Ambil screenshot perangkat ke berkas PNG
    Screenshot {
        /// Lokasi berkas PNG keluaran
        #[arg(value_name = "OUT.PNG", default_value = "screenshot.png")]
        output: PathBuf,
    },

    /// Tampilkan info detail perangkat (model, Android/API, ABI, layar, Wi-Fi IP, baterai)
    Info,

    /// Kirim deep link (ACTION_VIEW) ke perangkat
    Deeplink {
        /// URI target (contoh: myapp://home atau https://example.com)
        uri: String,
        /// Package target opsional
        #[arg(long, short = 'p')]
        package: Option<String>,
    },

    /// Ekstrak APK aplikasi terpasang dari perangkat ke berkas lokal
    Extract {
        /// Application ID (package name)
        application_id: String,
        /// Lokasi berkas APK keluaran
        #[arg(value_name = "OUT.APK")]
        output: Option<PathBuf>,
    },
}

fn main() {
    #[cfg(windows)]
    if std::env::args_os().len() > 1 {
        attach_parent_console();
    }

    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("Error: {}", err);
        process::exit(1);
    }
}

#[cfg(windows)]
fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
    }
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn run(cli: Cli) -> Result<(), RakitError> {
    match cli.command {
        None => {
            if let Err(e) = ui::run_gui() {
                eprintln!("Gagal membuka UI: {}", e);
                process::exit(1);
            }
            Ok(())
        }
        Some(Commands::Doctor) => cmd_doctor(),
        Some(Commands::Devices) => cmd_devices(),
        Some(Commands::Apps { all }) => cmd_apps(cli.serial.as_deref(), all),
        Some(Commands::Install {
            apk,
            downgrade,
            grant_permissions,
        }) => cmd_install(
            cli.serial.as_deref(),
            &apk,
            adb::InstallOptions {
                allow_downgrade: downgrade,
                grant_permissions,
            },
        ),
        Some(Commands::Logs { application_id }) => cmd_logs(cli.serial.as_deref(), &application_id),
        Some(Commands::Pair { addr, code }) => cmd_pair(&addr, &code),
        Some(Commands::Connect { addr }) => cmd_connect(&addr),
        Some(Commands::Screenshot { output }) => cmd_screenshot(cli.serial.as_deref(), &output),
        Some(Commands::Info) => cmd_info(cli.serial.as_deref()),
        Some(Commands::Deeplink { uri, package }) => {
            cmd_deeplink(cli.serial.as_deref(), &uri, package.as_deref())
        }
        Some(Commands::Extract {
            application_id,
            output,
        }) => cmd_extract(cli.serial.as_deref(), &application_id, output.as_deref()),
    }
}

fn cmd_doctor() -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    println!("ADB ditemukan : {}", adb.display());

    let ver = adb::adb_version(&adb)?;
    for line in ver.lines().map(str::trim).filter(|l| !l.is_empty()) {
        println!("  {}", line);
    }

    adb::check_server_connection(&adb)?;
    let devices = adb::list_devices(&adb)?;
    println!("Server ADB    : terhubung ({} perangkat terdeteksi)", devices.len());
    Ok(())
}

fn cmd_devices() -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;

    if devices.is_empty() {
        return Err(RakitError::NoDevices);
    }

    println!("Perangkat terdeteksi ({}):", devices.len());
    println!("{}", format_device_list(&devices));
    Ok(())
}

fn cmd_apps(serial: Option<&str>, include_all: bool) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let example = if include_all { "apps --all" } else { "apps" };
    let dev = select_device(&devices, serial, example)?;
    let pkgs = adb::list_packages(&adb, &dev.serial, !include_all)?;
    println!(
        "Aplikasi terpasang di {} ({}):",
        dev.serial,
        pkgs.len()
    );
    for pkg in pkgs {
        println!("  {}", pkg);
    }
    Ok(())
}

fn cmd_install(
    serial: Option<&str>,
    apk: &PathBuf,
    opts: adb::InstallOptions,
) -> Result<(), RakitError> {
    if !apk.exists() {
        return Err(RakitError::ApkNotFound(apk.clone()));
    }
    if !apk.is_file() {
        return Err(RakitError::InvalidApkPath(apk.clone()));
    }

    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let example = format!("install {}", apk.display());
    let dev = select_device(&devices, serial, &example)?;

    println!(
        "Memasang {} ke {} ({})...",
        apk.display(),
        dev.serial,
        dev.model.as_deref().unwrap_or("Android")
    );
    let out = adb::install_apk_with_options(&adb, &dev.serial, apk, opts)?;
    if !out.is_empty() {
        println!("{}", out);
    }
    println!("Selesai.");
    Ok(())
}

fn cmd_pair(addr: &str, code: &str) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let out = adb::wireless_pair(&adb, addr, code)?;
    println!("{}", out);
    Ok(())
}

fn cmd_connect(addr: &str) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let out = adb::wireless_connect(&adb, addr)?;
    println!("{}", out);
    Ok(())
}

fn cmd_screenshot(serial: Option<&str>, output: &PathBuf) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let example = format!("screenshot {}", output.display());
    let dev = select_device(&devices, serial, &example)?;
    adb::take_screenshot(&adb, &dev.serial, output)?;
    println!("Screenshot disimpan ke {}", output.display());
    Ok(())
}

fn cmd_logs(serial: Option<&str>, app_id: &str) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let example = format!("logs {}", app_id);
    let dev = select_device(&devices, serial, &example)?;

    adb::check_logcat_pid_support(&adb, &dev.serial)?;
    let pid = adb::find_main_pid(&adb, &dev.serial, app_id)?;

    println!(
        "Mengalirkan log '{}' (PID {}) dari {} — tekan Ctrl+C untuk berhenti.",
        app_id, pid, dev.serial
    );
    println!("(Catatan: jika proses dimulai ulang, jalankan kembali `rakit logs`.)\n");
    adb::stream_logcat(&adb, &dev.serial, pid)
}

fn cmd_info(serial: Option<&str>) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let dev = select_device(&devices, serial, "info")?;
    let info = adb::fetch_device_details(&adb, &dev.serial)?;
    println!("Serial    : {}", info.serial);
    println!("Model     : {} {}", info.manufacturer, info.model);
    println!("Android   : {} (API {})", info.android_version, info.sdk_version);
    println!("ABI       : {}", info.abi);
    println!("Screen    : {} ({})", info.resolution, info.density);
    println!("Wi-Fi IP  : {}", info.wifi_ip.as_deref().unwrap_or("-"));
    println!("Battery   : {}", info.battery_level.as_deref().unwrap_or("-"));
    Ok(())
}

fn cmd_deeplink(serial: Option<&str>, uri: &str, package: Option<&str>) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let dev = select_device(&devices, serial, &format!("deeplink {}", uri))?;
    let out = adb::send_deep_link(&adb, &dev.serial, uri, package)?;
    if !out.is_empty() {
        println!("{}", out);
    }
    Ok(())
}

fn cmd_extract(
    serial: Option<&str>,
    app_id: &str,
    output: Option<&std::path::Path>,
) -> Result<(), RakitError> {
    let adb = adb::find_adb(None)?;
    let devices = adb::list_devices(&adb)?;
    let dev = select_device(&devices, serial, &format!("extract {}", app_id))?;
    let dest = output
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("{}.apk", app_id)));
    adb::extract_app_apk(&adb, &dev.serial, app_id, &dest)?;
    println!("APK '{}' diekstrak ke {}", app_id, dest.display());
    Ok(())
}
