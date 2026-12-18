# Rakit v0.1

> **[Bahasa Indonesia](#bahasa-indonesia) | [English](#english)**

---

## Bahasa Indonesia

**Rakit** adalah aplikasi desktop (`eframe`/`egui`) sekaligus CLI berbasis Rust dalam satu binary tunggal untuk membantu developer Android mengelola perangkat, memasang APK, menjalankan kontrol aplikasi, dan membaca Logcat melalui Android Debug Bridge (ADB).

### Fitur UI Desktop

Jalankan `rakit` tanpa argumen untuk membuka antarmuka desktop:

- **Perangkat**: deteksi perangkat otomatis setiap 3 detik, pemilih `--serial`, tombol **Pakai**, **Logcat**, dan **Screenshot** (`PNG`), serta panel **Wireless ADB (Wi-Fi)** untuk **Connect**, **Disconnect All**, dan **Pair** (IP:Port + kode 6 digit).
- **Pasang APK**: menjalankan `adb -s SERIAL install -r` (data aplikasi dipertahankan), mendukung **drag & drop** file `.apk`, pemilih file, opsi tambahan `-d` (*allow downgrade*) dan `-g` (*grant runtime permissions*), serta riwayat hingga 5 APK terakhir.
- **Aplikasi**: menampilkan daftar paket terpasang (`pm list packages -3` atau semua paket), filter pencarian, serta aksi cepat **Logcat**, **Buka**, **Stop**, **Clear**, dan **Uninstall** (dengan konfirmasi dua klik).
- **Logcat**: mengalirkan `logcat --pid=PID` dengan pewarnaan baris, filter level (`V / D / I / W / E`), pencarian teks, **Auto-PID** (otomatis menyambung ke PID baru jika aplikasi restart/crash), **Auto-scroll**, **Salin**, dan **Simpan...** (`.txt`/`.log`).
- **Doctor**: memeriksa lokasi `adb`, versi, dan status server ADB, dilengkapi tombol **Restart ADB Server**. Jika `adb` tidak ditemukan, tersedia tombol **Download Platform-Tools (ZIP)**, tautan resmi Android SDK Platform-Tools, dan **Pilih adb.exe...** secara manual.
- **Command Palette (`Ctrl+K`) & CLI Preview**: navigasi cepat antar tab dan pratinjau perintah CLI yang setara di bagian bawah beserta tombol **Salin**.
- **Persistensi Pengaturan**: lokasi `adb` manual, riwayat APK, `application-id`, alamat Wireless ADB, dan preferensi UI otomatis disimpan di `%APPDATA%\rakit\config.cfg` (Windows) atau `~/.config/rakit/config.cfg` (macOS/Linux).

### Perintah CLI

| Perintah | Deskripsi |
| --- | --- |
| `rakit` | Membuka antarmuka desktop (GUI). |
| `rakit doctor` | Memeriksa ketersediaan `adb`, versi, dan koneksi ke server ADB. |
| `rakit devices` | Menampilkan nomor seri, status, dan model perangkat dari `adb devices -l`. |
| `rakit apps [--all]` | Menampilkan daftar aplikasi terpasang (default: aplikasi pihak ketiga `-3`). |
| `rakit install [-d] [-g] <FILE.APK>` | Memasang atau memperbarui APK (`-r`), dengan opsi opsional `-d` (downgrade) dan `-g` (izin runtime). |
| `rakit logs <APPLICATION_ID>` | Mengalirkan `adb -s SERIAL logcat --pid=PID` ke terminal. |
| `rakit pair <ADDR> <CODE>` | Pairing Wireless Debugging (Android 11+). |
| `rakit connect <ADDR>` | Menyambungkan perangkat melalui Wireless ADB (TCP/IP). |
| `rakit screenshot [OUT.PNG]` | Mengambil screenshot perangkat ke berkas PNG (default: `screenshot.png`). |

Opsi global:
- `-s, --serial <SERIAL>` — menentukan nomor seri perangkat target (bisa diletakkan sebelum maupun sesudah subperintah).

### Pencarian ADB Otomatis

Rakit mencari binary `adb` secara berurutan di:
1. Lokasi `adb` manual yang dipilih dari GUI (jika ada)
2. Variabel lingkungan `RAKIT_ADB` / `ADB_PATH`
3. `PATH` sistem
4. `ANDROID_HOME` dan `ANDROID_SDK_ROOT` (`platform-tools`)
5. Folder SDK/instalasi umum sesuai OS (mis. `%LOCALAPPDATA%\Android\Sdk\platform-tools`, `C:\Android\platform-tools`, `C:\Laragon\bin\android\platform-tools`, Scoop/Chocolatey di Windows; `~/Library/Android/sdk/platform-tools` di macOS; `~/Android/Sdk/platform-tools` di Linux)
6. Folder di sebelah executable `rakit` (termasuk subfolder `platform-tools`)

### Prasyarat & Build dari Kode Sumber

1. **Android SDK Platform-Tools (`adb`)** (bisa diunduh langsung melalui tautan di GUI jika belum terpasang).
2. **Rust toolchain** (hanya jika mem-build dari kode sumber).

Di Windows dengan MinGW/GNU toolchain:

```powershell
cargo +stable-x86_64-pc-windows-gnu build --release
```

Binary hasil kompilasi berada di `target\release\rakit.exe`.

Untuk menjalankan unit test:

```powershell
cargo +stable-x86_64-pc-windows-gnu test
```

### Aturan Pemilihan Perangkat & Penanganan Kesalahan

- **1 perangkat berstatus `device`**: dipilih otomatis tanpa perlu `--serial`.
- **Lebih dari 1 perangkat tanpa `--serial`**: Rakit menolak memilih otomatis dan meminta `--serial` (atau memilih di GUI).
- **`unauthorized` / `offline`**: menampilkan panduan penyambungan ulang atau persetujuan dialog USB debugging.
- **Signature APK berbeda (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`)**: Rakit menampilkan alasan asli dari ADB dan **tidak menghapus aplikasi secara otomatis** agar data lokal tidak hilang.

---

## English

**Rakit** is a single-binary Rust desktop application (`eframe`/`egui`) and CLI tool that helps Android developers manage devices, install APKs, control installed apps, and stream Logcat over Android Debug Bridge (ADB).

### Desktop UI Features

Run `rakit` with no arguments to launch the desktop interface:

- **Devices (`Perangkat`)**: auto-polls every 3 seconds, `--serial` picker, **Use (`Pakai`)**, **Logcat**, and **Screenshot** (`PNG`) actions, plus a **Wireless ADB (Wi-Fi)** panel for **Connect**, **Disconnect All**, and **Pair** (`IP:Port` + 6-digit code).
- **Install APK (`Pasang APK`)**: runs `adb -s SERIAL install -r` (preserving app data), supports `.apk` **drag & drop**, file picker, optional `-d` (allow downgrade) and `-g` (grant all runtime permissions) flags, and a history of up to 5 recent APKs.
- **Apps (`Aplikasi`)**: lists installed packages (`pm list packages -3` or all packages), search filter, and quick actions: **Logcat**, **Launch (`Buka`)**, **Force Stop (`Stop`)**, **Clear Data (`Clear`)**, and **Uninstall** (with two-click confirmation).
- **Logcat**: streams `logcat --pid=PID` with color-coded log lines, level filters (`V / D / I / W / E`), text search, **Auto-PID** (automatically reconnects to the new PID if the app restarts or crashes), **Auto-scroll**, **Copy (`Salin`)**, and **Save (`Simpan...`)** to `.txt`/`.log`.
- **Doctor**: checks `adb` location, version, and ADB server status, with a **Restart ADB Server** button. When `adb` is missing, provides a **Download Platform-Tools (ZIP)** button, official Android SDK Platform-Tools link, and a manual **Select `adb`...** picker.
- **Command Palette (`Ctrl+K`) & CLI Preview**: quick tab/action switcher and a live equivalent CLI command bar with a copy button.
- **Persistent Settings**: manual `adb` path, recent APK history, `application-id`, Wireless ADB address, and UI preferences are automatically saved to `%APPDATA%\rakit\config.cfg` (Windows) or `~/.config/rakit/config.cfg` (macOS/Linux).

### CLI Commands

| Command | Description |
| --- | --- |
| `rakit` | Launch the desktop GUI. |
| `rakit doctor` | Check `adb` availability, version, and ADB server connection. |
| `rakit devices` | List serial numbers, states, and models from `adb devices -l`. |
| `rakit apps [--all]` | List installed packages (defaults to third-party apps `-3`). |
| `rakit install [-d] [-g] <FILE.APK>` | Install or update an APK (`-r`), with optional `-d` (downgrade) and `-g` (grant permissions). |
| `rakit logs <APPLICATION_ID>` | Stream `adb -s SERIAL logcat --pid=PID` to the terminal. |
| `rakit pair <ADDR> <CODE>` | Pair a Wireless Debugging device (Android 11+). |
| `rakit connect <ADDR>` | Connect to a device over Wireless ADB (TCP/IP). |
| `rakit screenshot [OUT.PNG]` | Capture a device screenshot to a PNG file (default: `screenshot.png`). |

Global option:
- `-s, --serial <SERIAL>` — specify the target device serial number (can be placed before or after any subcommand).

### Automatic ADB Discovery

Rakit automatically searches for `adb` in the following order:
1. Manual `adb` path selected in the GUI (if set)
2. `RAKIT_ADB` / `ADB_PATH` environment variables
3. System `PATH`
4. `ANDROID_HOME` and `ANDROID_SDK_ROOT` (`platform-tools`)
5. Common OS SDK locations (e.g. `%LOCALAPPDATA%\Android\Sdk\platform-tools`, `C:\Android\platform-tools`, `C:\Laragon\bin\android\platform-tools`, Scoop/Chocolatey on Windows; `~/Library/Android/sdk/platform-tools` on macOS; `~/Android/Sdk/platform-tools` on Linux)
6. Next to the `rakit` executable (including a `platform-tools` subfolder)

### Prerequisites & Building from Source

1. **Android SDK Platform-Tools (`adb`)** (can also be downloaded directly from the link in the GUI if missing).
2. **Rust toolchain** (only required when building from source).

On Windows with the MinGW/GNU toolchain:

```powershell
cargo +stable-x86_64-pc-windows-gnu build --release
```

The compiled binary is output to `target\release\rakit.exe`.

To run the unit tests:

```powershell
cargo +stable-x86_64-pc-windows-gnu test
```

### Device Selection Rules & Error Handling

- **Single `device`**: automatically selected without `--serial`.
- **Multiple devices without `--serial`**: Rakit refuses to auto-select and prompts for `--serial` (or manual selection in the GUI).
- **`unauthorized` / `offline`**: displays guidance to approve the USB debugging prompt or reconnect the cable/emulator.
- **Signature mismatch (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`)**: Rakit surfaces the original ADB error and **does not uninstall the existing app automatically**, keeping local app data safe.

---

## Arsitektur / Architecture

- [`src/config.rs`](src/config.rs) — Persistensi konfigurasi lokal / local configuration persistence.
- [`src/main.rs`](src/main.rs) — CLI argument parsing (`clap`) and command dispatch, launching GUI when no subcommand is given.
- [`src/gui.rs`](src/gui.rs) — Desktop UI (`eframe`/`egui`) and background worker threads.
- [`src/adb.rs`](src/adb.rs) — ADB discovery, command execution, package management, Wireless ADB, screenshot, and logcat parsing.
- [`src/device.rs`](src/device.rs) — `adb devices -l` parser and device selection rules.
- [`src/error.rs`](src/error.rs) — Structured error types (`thiserror`).
