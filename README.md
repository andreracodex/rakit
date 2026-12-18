<p align="center">
  <img src="screen/rakit.jpeg" alt="Rakit - Android Dev Tool" width="820" />
</p>

<h1 align="center">Rakit v0.1</h1>

<p align="center">
  <strong>Desktop GUI &amp; CLI berbasis Rust untuk developer Android via ADB.</strong><br/>
  <em>Single-binary Rust Desktop GUI &amp; CLI for Android developers via ADB.</em>
</p>

<p align="center">
  <a href="#bahasa-indonesia">Bahasa Indonesia</a> •
  <a href="#english">English</a> •
  <a href="#tangkapan-layar--screenshots">Screenshots</a> •
  <a href="#arsitektur--architecture">Architecture</a>
</p>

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

- **Perangkat & Wireless ADB**
  - Deteksi perangkat otomatis setiap 3 detik dengan pemilih `--serial`.
  - Aksi cepat per perangkat: **Pakai**, **Logcat**, dan **Screenshot** (simpan PNG via `screencap`).
  - Panel **Wireless ADB (Wi-Fi)** untuk **Connect**, **Disconnect All**, dan **Pair** (`IP:Port` + kode 6 digit).
- **Pasang APK**
  - Memasang atau memperbarui APK (`adb install -r`) tanpa menghapus data aplikasi.
  - Mendukung **drag & drop** file `.apk`, file picker, opsi `-d` (*allow downgrade*) dan `-g` (*grant runtime permissions*), serta riwayat 5 APK terakhir.
- **Aplikasi Terpasang**
  - Menampilkan daftar paket terpasang (`pm list packages -3` atau semua paket) dengan kotak pencarian.
  - Aksi cepat: **Logcat**, **Buka**, **Stop**, **Clear**, dan **Uninstall** (konfirmasi dua klik).
- **Logcat**
  - Mengalirkan `logcat --pid=PID` dengan pewarnaan baris, filter level (`V / D / I / W / E`), dan pencarian teks.
  - **Auto-PID** (otomatis menyambung ke PID baru saat app crash/restart), **Auto-scroll**, **Salin**, dan **Simpan...** (`.txt`/`.log`).
- **Doctor & Pencarian ADB Otomatis**
  - Memeriksa lokasi `adb`, versi, dan status server, dilengkapi tombol **Restart ADB Server**.
  - Mencari `adb` otomatis di `RAKIT_ADB`/`ADB_PATH`, `PATH`, `ANDROID_HOME`/`ANDROID_SDK_ROOT`, folder SDK umum, dan folder sebelah `rakit.exe`.
  - Jika `adb` belum ditemukan, tersedia tombol **Download Platform-Tools (ZIP)**, tautan resmi Android SDK, dan pemilih `adb.exe` manual.
- **Command Palette (`Ctrl+K`), CLI Preview & Persistensi**
  - Navigasi cepat via `Ctrl+K` dan pratinjau perintah CLI yang setara di bagian bawah.
  - Lokasi `adb` manual, riwayat APK, `application-id`, alamat Wireless ADB, dan preferensi UI otomatis tersimpan di `%APPDATA%\rakit\config.cfg` (Windows) atau `~/.config/rakit/config.cfg` (macOS/Linux).

### Perintah CLI

| Perintah | Deskripsi |
| --- | --- |
| `rakit` | Membuka antarmuka desktop (GUI). |
| `rakit doctor` | Memeriksa `adb`, versi, dan koneksi ke server ADB. |
| `rakit devices` | Menampilkan daftar perangkat dari `adb devices -l`. |
| `rakit apps [--all]` | Menampilkan daftar aplikasi terpasang (default: pihak ketiga `-3`). |
| `rakit install [-d] [-g] <FILE.APK>` | Memasang/memperbarui APK (`-r`), opsional `-d` dan `-g`. |
| `rakit logs <APPLICATION_ID>` | Mengalirkan `logcat --pid=PID` langsung ke terminal. |
| `rakit pair <ADDR> <CODE>` | Pairing Wireless Debugging (Android 11+). |
| `rakit connect <ADDR>` | Menyambungkan perangkat via Wireless ADB (TCP/IP). |
| `rakit screenshot [OUT.PNG]` | Mengambil screenshot perangkat ke PNG (default: `screenshot.png`). |

Opsi global: `-s, --serial <SERIAL>` (bisa diletakkan sebelum atau sesudah subperintah).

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

- **Devices & Wireless ADB**
  - Auto-polls connected devices every 3 seconds with a `--serial` selector.
  - Quick actions per device: **Use (`Pakai`)**, **Logcat**, and **Screenshot** (saves PNG via `screencap`).
  - **Wireless ADB (Wi-Fi)** panel for **Connect**, **Disconnect All**, and **Pair** (`IP:Port` + 6-digit code).
- **Install APK**
  - Installs or updates APKs (`adb install -r`) while preserving existing app data.
  - Supports `.apk` **drag & drop**, file picker, `-d` (allow downgrade) and `-g` (grant all runtime permissions) flags, plus a history of the last 5 APKs.
- **Installed Apps**
  - Lists installed packages (`pm list packages -3` or all packages) with a live search filter.
  - Quick actions: **Logcat**, **Launch (`Buka`)**, **Force Stop (`Stop`)**, **Clear Data (`Clear`)**, and **Uninstall** (two-click confirmation).
- **Logcat**
  - Streams `logcat --pid=PID` with color-coded lines, level toggles (`V / D / I / W / E`), and text search.
  - **Auto-PID** (automatically reconnects to the new PID on app restart/crash), **Auto-scroll**, **Copy**, and **Save** (`.txt`/`.log`).
- **Doctor & Automatic ADB Discovery**
  - Checks `adb` path, version, and server status, with a **Restart ADB Server** button.
  - Automatically searches `RAKIT_ADB`/`ADB_PATH`, `PATH`, `ANDROID_HOME`/`ANDROID_SDK_ROOT`, common OS SDK paths, and next to `rakit.exe`.
  - When `adb` is missing, provides a **Download Platform-Tools (ZIP)** button, official Android SDK link, and manual `adb` picker.
- **Command Palette (`Ctrl+K`), CLI Preview & Persistent Settings**
  - Quick navigation via `Ctrl+K` and a live equivalent CLI command bar at the bottom.
  - Manual `adb` path, APK history, `application-id`, Wireless ADB address, and UI preferences are saved to `%APPDATA%\rakit\config.cfg` (Windows) or `~/.config/rakit/config.cfg` (macOS/Linux).

### CLI Commands

| Command | Description |
| --- | --- |
| `rakit` | Launch the desktop GUI. |
| `rakit doctor` | Check `adb` availability, version, and ADB server connection. |
| `rakit devices` | List devices from `adb devices -l`. |
| `rakit apps [--all]` | List installed packages (defaults to third-party apps `-3`). |
| `rakit install [-d] [-g] <FILE.APK>` | Install or update an APK (`-r`), with optional `-d` and `-g`. |
| `rakit logs <APPLICATION_ID>` | Stream `logcat --pid=PID` directly to the terminal. |
| `rakit pair <ADDR> <CODE>` | Pair a Wireless Debugging device (Android 11+). |
| `rakit connect <ADDR>` | Connect to a device over Wireless ADB (TCP/IP). |
| `rakit screenshot [OUT.PNG]` | Capture a device screenshot to PNG (default: `screenshot.png`). |

Global option: `-s, --serial <SERIAL>` (can be placed before or after any subcommand).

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
- [`src/gui.rs`](src/gui.rs) — Desktop UI (`eframe`/`egui`) & background worker threads.
- [`src/adb.rs`](src/adb.rs) — ADB discovery, command execution, package management, Wireless ADB, screenshot, and logcat parsing.
- [`src/device.rs`](src/device.rs) — `adb devices -l` parser & device selection rules.
- [`src/config.rs`](src/config.rs) — Local configuration persistence (`config.cfg`).
- [`src/error.rs`](src/error.rs) — Structured error types (`thiserror`).
