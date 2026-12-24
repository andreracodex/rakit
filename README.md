<p align="center">
  <img src="screen/rakit.jpeg" alt="Rakit - Android Dev Tool" width="820" />
</p>

<h1 align="center">Rakit v0.1</h1>

<p align="center">
  <strong>Desktop GUI &amp; CLI berbasis Rust untuk developer Android via ADB.</strong><br/>
  <em>Single-binary Rust Desktop GUI &amp; CLI for Android developers via ADB.</em>
</p>

<p align="center">
  <a href="#download">Download</a> •
  <a href="#bahasa-indonesia">Bahasa Indonesia</a> •
  <a href="#english">English</a> •
  <a href="docs/USAGE.md">Panduan Lengkap / Usage Guide</a> •
  <a href="#tangkapan-layar--screenshots">Screenshots</a> •
  <a href="#arsitektur--architecture">Architecture</a>
</p>

---

## Download

Unduh binary siap pakai (tanpa perlu install Rust) dari [GitHub Releases](https://github.com/andreracodex/rakit/releases):

| Platform | File | Link Download |
| --- | --- | --- |
| **Windows (x64)** | `rakit.exe` (`.zip`) | [Download rakit-windows-x86_64.zip](https://github.com/andreracodex/rakit/releases/latest/download/rakit-windows-x86_64.zip) |
| **macOS (Apple Silicon)** | `rakit` (`.tar.gz`) | [Download rakit-macos-arm64.tar.gz](https://github.com/andreracodex/rakit/releases/latest/download/rakit-macos-arm64.tar.gz) |
| **macOS (Intel)** | `rakit` (`.tar.gz`) | [Download rakit-macos-x86_64.tar.gz](https://github.com/andreracodex/rakit/releases/latest/download/rakit-macos-x86_64.tar.gz) |
| **Linux (x64)** | `rakit` (`.tar.gz`) | [Download rakit-linux-x86_64.tar.gz](https://github.com/andreracodex/rakit/releases/latest/download/rakit-linux-x86_64.tar.gz) |

---

## Tangkapan Layar / Screenshots

| Perangkat / Devices | Pasang APK / Install APK |
| :---: | :---: |
| <img src="screen/devices.jpeg" alt="Perangkat" width="400" /> | <img src="screen/pasang-apk.jpeg" alt="Pasang APK" width="400" /> |

| Aplikasi / Apps | Logcat |
| :---: | :---: |
| <img src="screen/aplikasi-terpasang.jpeg" alt="Aplikasi Terpasang" width="400" /> | <img src="screen/log-cat.jpeg" alt="Logcat" width="400" /> |

<p align="center">
  <strong>Doctor (ADB Check &amp; Server)</strong><br/>
  <img src="screen/doctor-adb.jpeg" alt="Doctor ADB" width="460" />
</p>

---

## Bahasa Indonesia

**Rakit** adalah aplikasi desktop (`eframe`/`egui`) sekaligus CLI dalam satu binary tunggal untuk mengelola perangkat Android, memasang APK, mengontrol aplikasi terpasang, dan memantau Logcat melalui Android Debug Bridge (ADB).

### Fitur Utama

- **Perangkat, Info Detail, Screen Record & Wireless ADB**
  - Deteksi perangkat otomatis setiap 3 detik dengan ikon tipe perangkat (**Mobile**, **Tablet**, **Android TV**, **Wear OS**, **Emulator**) dan pemilih `--serial` (klik ulang **Dipakai / Active** untuk kembali ke Auto).
  - Aksi cepat per perangkat: **Pakai**, **Mirror (`scrcpy`)**, **Logcat**, **Tangkapan Layar** (PNG via `screencap`), dan **Rekam** (MP4 via `screenrecord`).
  - Panel **Info Detail Perangkat** yang dapat disembunyikan/ditampilkan (Model, Android/API level, ABI, resolusi & densitas layar, IP Wi-Fi, level baterai) dilengkapi tombol **Buat Bugreport** (`.zip`).
  - Panel **Wireless ADB (Wi-Fi)** dengan tombol **Pindai Jaringan** (mDNS + TCP:5555 + alamat tersimpan), **Sambungkan**, **Putuskan Semua**, **Pasangkan** (`IP:Port` + kode 6 digit), serta **riwayat 5 alamat terakhir**.
  - Panel **Android Emulator (AVD)** untuk melihat daftar AVD (`emulator -list-avds`) dan menjalankannya langsung (termasuk opsi **Cold Boot**).
- **Pasang & Reverse APK**
  - Memasang atau memperbarui APK (`adb install -r`) tanpa menghapus data aplikasi.
  - Mendukung **drag & drop** file `.apk`, file picker, **Inspeksi APK** (`aapt2`), **Split APKs (`install-multiple`)**, opsi `-d` (*allow downgrade*) dan `-g` (*grant runtime permissions*), serta riwayat 5 APK terakhir.
  - **APK Content Explorer** bawaan (melihat daftar `classes*.dex`, ABI `lib/`, dan isi file di dalam `.apk` dengan filter pencarian).
  - **Reverse / Decompile APK**: pilih APK lokal atau **ambil langsung dari daftar aplikasi di HP**, lalu buka di **JADX-GUI** atau decompile dengan **jadx** / **apktool**.
- **Aplikasi Terpasang**
  - Menampilkan daftar paket terpasang (`pm list packages -3` atau semua paket) dengan kotak pencarian.
  - Aksi cepat: **Info** (`versionName`, `versionCode`, `targetSdk` & **Grant/Revoke** izin runtime), **Logcat**, **Ekstrak APK** (`pm path` + `adb pull`), **Buka**, **Hentikan**, **Hapus Data**, dan **Hapus** (konfirmasi dua klik).
- **Logcat**
  - Pemilih **Pilih App** yang dapat difilter ketik langsung dari daftar aplikasi perangkat, dilengkapi tombol **Buka App** untuk menjalankan aplikasi sebelum streaming.
  - Mengalirkan `logcat -v threadtime` per aplikasi (`--pid=PID`) maupun mode **Semua Proses** (`All-Process`).
  - Pewarnaan level (`V / D / I / W / E`), sorotan khusus baris **Crash / Exception**, tombol **Hanya Crash**, filter teks & **Regex**, **PID Otomatis**, **Gulir Otomatis**, **Salin**, dan **Simpan...** (`.txt`/`.log`).
- **Berkas Perangkat (File Explorer)**
  - Menjelajah direktori perangkat (`/sdcard`, `/sdcard/Download`, `/sdcard/Pictures`, atau path kustom) serta **App Data (`run-as <package>`)** untuk `shared_prefs` & `databases` aplikasi *debuggable*.
  - Mendukung **drag & drop upload**, **Unggah File (`adb push`)**, **Unduh (`adb pull`)**, dan **Hapus** (konfirmasi dua klik).
- **Alat Developer (Tools)**
  - **Port Forwarding** (`adb reverse` & `adb forward`) dengan preset port (`:8080`, `:8081`, `:3000`) dan daftar aturan aktif.
  - **Deep Link & Intent Tester** (`am start -W -a ... -d ...`) untuk menguji deep link atau custom intent, lengkap dengan **riwayat 5 URI terakhir**.
  - **Kirim Teks ke Perangkat** (`adb shell input text`), **Developer Toggles** (Dark Mode, Skala Animasi `0x`/`1x`, Layout Bounds, Wi-Fi, Mobile Data), serta **Simulasi Baterai** (`0%–100%`, Unplug, Reset).
- **Doctor & Pencarian ADB Otomatis**
  - Memeriksa lokasi `adb`, versi, dan status server, dilengkapi tombol **Restart Server ADB**.
  - Mencari `adb` otomatis di `RAKIT_ADB`/`ADB_PATH`, `PATH`, `ANDROID_HOME`/`ANDROID_SDK_ROOT`, folder SDK umum, dan folder sebelah `rakit.exe`.
  - Jika `adb` belum ditemukan, tersedia tombol **Unduh Platform-Tools (ZIP)**, tautan resmi Android SDK, dan pemilih `adb.exe` manual.
- **Splash Screen, Mode GUI Tanpa CMD, Bahasa (`ID / EN`), Shortcut & Persistensi**
  - Splash screen saat startup dan berjalan langsung tanpa jendela CMD di Windows (output terminal tetap aktif saat dipanggil dengan argumen CLI).
  - Tombol ganti bahasa **ID / EN** di Top Bar (seluruh tombol dan label menyesuaikan bahasa aktif).
  - Shortcut keyboard: `Ctrl+K` (Command Palette), `Ctrl+R` (Refresh tab aktif), `Ctrl+S` (Screenshot cepat), `Ctrl+L` (Bersihkan Logcat), `Ctrl+1`–`Ctrl+8` (pindah tab cepat, termasuk tab **Bantuan / Help**), `Ctrl+Tab` (pindah tab).
  - Pratinjau perintah CLI yang setara di bagian bawah serta persistensi pengaturan di `%APPDATA%\rakit\config.cfg` (Windows) atau `~/.config/rakit/config.cfg` (macOS/Linux).

### Perintah CLI

| Perintah | Deskripsi |
| --- | --- |
| `rakit` | Membuka antarmuka desktop (GUI). |
| `rakit doctor` | Memeriksa `adb`, versi, dan koneksi ke server ADB. |
| `rakit devices` | Menampilkan daftar perangkat dari `adb devices -l`. |
| `rakit info` | Menampilkan info detail perangkat (model, Android/API, ABI, layar, IP Wi-Fi, baterai). |
| `rakit apps [--all]` | Menampilkan daftar aplikasi terpasang (default: pihak ketiga `-3`). |
| `rakit install [-d] [-g] <FILE.APK>` | Memasang/memperbarui APK (`-r`), opsional `-d` dan `-g`. |
| `rakit extract <APPLICATION_ID> [OUT.APK]` | Mengekstrak APK aplikasi terpasang dari perangkat ke berkas lokal. |
| `rakit logs <APPLICATION_ID>` | Mengalirkan `logcat --pid=PID` langsung ke terminal. |
| `rakit pair <ADDR> <CODE>` | Pairing Wireless Debugging (Android 11+). |
| `rakit connect <ADDR>` | Menyambungkan perangkat via Wireless ADB (TCP/IP). |
| `rakit screenshot [OUT.PNG]` | Mengambil screenshot perangkat ke PNG (default: `screenshot.png`). |
| `rakit deeplink <URI> [-p <PKG>]` | Mengirim deep link (`ACTION_VIEW`) ke perangkat. |

Opsi global: `-s, --serial <SERIAL>` (bisa diletakkan sebelum atau sesudah subperintah).

### Panduan Penggunaan

Lihat dokumentasi langkah demi langkah (GUI, CLI, shortcut, konfigurasi, dan troubleshooting) di **[docs/USAGE.md](docs/USAGE.md)**.

### Build & Pengujian

Di Windows (MinGW/GNU toolchain), cukup jalankan skrip yang tersedia:

```powershell
.\build.bat
```

Atau jalankan secara manual:

```powershell
cargo +stable-x86_64-pc-windows-gnu test
cargo +stable-x86_64-pc-windows-gnu build --release
```

Binary hasil kompilasi berada di `target\release\rakit.exe`.

### Aturan Perangkat & Penanganan Kesalahan

- **1 perangkat `device`**: dipilih otomatis tanpa `--serial`.
- **Lebih dari 1 perangkat tanpa `--serial`**: Rakit menolak memilih otomatis dan meminta `--serial`.
- **`unauthorized` / `offline`**: menampilkan panduan persetujuan USB debugging atau sambung ulang perangkat.
- **Signature berbeda (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`)**: Rakit menampilkan alasan asli ADB dan **tidak menghapus aplikasi otomatis** agar data lokal tetap aman.

---

## English

**Rakit** is a single-binary Rust desktop application (`eframe`/`egui`) and CLI tool for Android developers to manage devices, install APKs, control installed apps, and stream Logcat over Android Debug Bridge (ADB).

### Key Features

- **Devices, Device Details, Screen Record & Wireless ADB**
  - Auto-polls connected devices every 3 seconds with form-factor vector icons (**Mobile**, **Tablet**, **Android TV**, **Wear OS**, **Emulator**) and a `--serial` selector (click **Active** again to return to Auto).
  - Quick actions per device: **Use**, **Mirror (`scrcpy`)**, **Logcat**, **Screenshot** (PNG via `screencap`), and **Record** (MP4 via `screenrecord`).
  - Collapsible **Device Details** card (Model, Android/API level, ABI, screen resolution & density, Wi-Fi IP, battery level) with a **Create Bugreport** (`.zip`) button.
  - **Wireless ADB (Wi-Fi)** panel with **Scan Network** (mDNS + TCP:5555 + saved addresses), **Connect**, **Disconnect All**, **Pair** (`IP:Port` + 6-digit code), plus **recent 5-address history**.
  - **Android Emulator (AVD)** panel to list installed AVDs (`emulator -list-avds`) and launch them directly (with **Cold Boot** option).
- **Install & Reverse APK**
  - Installs or updates APKs (`adb install -r`) while preserving existing app data.
  - Supports `.apk` **drag & drop**, file picker, **Inspect APK** (`aapt2`), **Split APKs (`install-multiple`)**, `-d` (allow downgrade) and `-g` (grant all runtime permissions) flags, plus a history of the last 5 APKs.
  - Built-in **APK Content Explorer** (lists `classes*.dex`, native `lib/` ABIs, and searchable ZIP entries).
  - **Reverse / Decompile APK**: use a local `.apk` or **pull directly from installed device apps**, then launch **JADX-GUI** or decompile via **jadx** / **apktool**.
- **Installed Apps**
  - Lists installed packages (`pm list packages -3` or all packages) with a live search filter.
  - Quick actions: **Info** (`versionName`, `versionCode`, `targetSdk` & **Grant/Revoke** runtime permissions), **Logcat**, **Extract APK** (`pm path` + `adb pull`), **Launch**, **Stop**, **Clear**, and **Uninstall** (two-click confirmation).
- **Logcat**
  - Searchable **Pick App** dropdown populated from installed device apps, plus a **Launch App** button to start the app directly from the Logcat tab.
  - Streams `logcat -v threadtime` per app (`--pid=PID`) or in **All-Process** mode.
  - Color-coded levels (`V / D / I / W / E`), **Crash / Exception** highlighting, **Crashes Only** toggle, substring & **Regex** filter, **Auto-PID**, **Auto-scroll**, **Copy**, and **Save...** (`.txt`/`.log`).
- **Device Files (File Explorer)**
  - Browse device directories (`/sdcard`, `/sdcard/Download`, `/sdcard/Pictures`, or custom paths) plus **App Data (`run-as <package>`)** for `shared_prefs` & `databases` of debuggable apps.
  - Supports **drag & drop upload**, **Upload File (`adb push`)**, **Download (`adb pull`)**, and **Delete** (two-click confirmation).
- **Developer Tools**
  - **Port Forwarding** (`adb reverse` & `adb forward`) with port presets (`:8080`, `:8081`, `:3000`) and active rule management.
  - **Deep Link & Intent Tester** (`am start -W -a ... -d ...`) for testing deep links or custom intents, with **recent 5-URI history**.
  - **Send Text to Device** (`adb shell input text`), **Developer Toggles** (Dark Mode, Animation Scale `0x`/`1x`, Layout Bounds, Wi-Fi, Mobile Data), and **Battery Simulation** (`0%–100%`, Unplug, Reset).
- **Doctor & Automatic ADB Discovery**
  - Checks `adb` path, version, and server status, with a **Restart ADB Server** button.
  - Automatically searches `RAKIT_ADB`/`ADB_PATH`, `PATH`, `ANDROID_HOME`/`ANDROID_SDK_ROOT`, common OS SDK paths, and next to `rakit.exe`.
  - When `adb` is missing, provides a **Download Platform-Tools (ZIP)** button, official Android SDK link, and manual `adb` picker.
- **Splash Screen, Console-Free GUI, Bilingual UI (`ID / EN`), Shortcuts & Settings**
  - Startup splash screen and console-free GUI launch on Windows (while still attaching to the parent terminal when invoked with CLI arguments).
  - **ID / EN** language switcher in the Top Bar (all buttons and labels adapt to the active language).
  - Keyboard shortcuts: `Ctrl+K` (Command Palette), `Ctrl+R` (Refresh active tab), `Ctrl+S` (Quick screenshot), `Ctrl+L` (Clear Logcat), `Ctrl+1`–`Ctrl+8` (quick tab switching including **Help**), `Ctrl+Tab` (cycle tabs).
  - Live equivalent CLI command bar at the bottom and persistent settings saved to `%APPDATA%\rakit\config.cfg` (Windows) or `~/.config/rakit/config.cfg` (macOS/Linux).

### CLI Commands

| Command | Description |
| --- | --- |
| `rakit` | Launch the desktop GUI. |
| `rakit doctor` | Check `adb` availability, version, and ADB server connection. |
| `rakit devices` | List devices from `adb devices -l`. |
| `rakit info` | Show detailed device info (model, Android/API, ABI, screen, Wi-Fi IP, battery). |
| `rakit apps [--all]` | List installed packages (defaults to third-party apps `-3`). |
| `rakit install [-d] [-g] <FILE.APK>` | Install or update an APK (`-r`), with optional `-d` and `-g`. |
| `rakit extract <APPLICATION_ID> [OUT.APK]` | Extract an installed APK from the device to a local file. |
| `rakit logs <APPLICATION_ID>` | Stream `logcat --pid=PID` directly to the terminal. |
| `rakit pair <ADDR> <CODE>` | Pair a Wireless Debugging device (Android 11+). |
| `rakit connect <ADDR>` | Connect to a device over Wireless ADB (TCP/IP). |
| `rakit screenshot [OUT.PNG]` | Capture a device screenshot to PNG (default: `screenshot.png`). |
| `rakit deeplink <URI> [-p <PKG>]` | Send a deep link (`ACTION_VIEW`) to the device. |

Global option: `-s, --serial <SERIAL>` (can be placed before or after any subcommand).

### Usage Guide

For complete step-by-step documentation (GUI tabs, CLI examples, shortcuts, configuration, and troubleshooting), see **[docs/USAGE.md](docs/USAGE.md)**.

### Building & Testing

On Windows (MinGW/GNU toolchain), run the included build script:

```powershell
.\build.bat
```

Or run manually:

```powershell
cargo +stable-x86_64-pc-windows-gnu test
cargo +stable-x86_64-pc-windows-gnu build --release
```

The compiled binary is placed at `target\release\rakit.exe`.

### Device Selection Rules & Error Handling

- **Single `device`**: selected automatically without `--serial`.
- **Multiple devices without `--serial`**: Rakit refuses to auto-select and requires `--serial`.
- **`unauthorized` / `offline`**: displays guidance to approve the USB debugging prompt or reconnect the device.
- **Signature mismatch (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`)**: Rakit displays the original ADB error and **never uninstalls the app automatically**, keeping local data safe.

---

## Arsitektur / Architecture

- [`src/main.rs`](src/main.rs) — CLI argument parsing (`clap`) & command dispatch; launches GUI when no subcommand is given.
- [`src/ui/`](src/ui/mod.rs) — Modular Desktop UI (`eframe`/`egui`) & background worker threads (`devices.rs`, `install.rs`, `apps.rs`, `logcat.rs`, `files.rs`, `tools.rs`, `doctor.rs`).
- [`src/adb.rs`](src/adb.rs) — ADB discovery, command execution, package management, Wireless ADB, screenshot, screenrecord, port forwarding, deep links, file transfer, and logcat parsing.
- [`src/device.rs`](src/device.rs) — `adb devices -l` parser & device selection rules.
- [`src/pattern.rs`](src/pattern.rs) — Zero-dependency regex matcher for Logcat filtering.
- [`src/reverse.rs`](src/reverse.rs) — Built-in APK ZIP Central Directory parser & `jadx` / `apktool` integration.
- [`src/config.rs`](src/config.rs) — Local configuration persistence (`config.cfg`).
- [`src/error.rs`](src/error.rs) — Structured error types (`thiserror`).
- [`build.rs`](build.rs) — Embeds Windows `.exe` icon from [`screen/favicon.ico`](screen/favicon.ico) during Windows builds.
- [`.github/workflows/`](.github/workflows/ci.yml) — Multi-platform CI & Release pipelines (Windows, macOS, Linux).
