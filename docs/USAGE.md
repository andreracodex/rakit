# Panduan Penggunaan Lengkap Rakit / Complete Rakit Usage Guide

<p align="center">
  <a href="#bahasa-indonesia">Bahasa Indonesia</a> •
  <a href="#english">English</a>
</p>

---

## Bahasa Indonesia

Dokumen ini menjelaskan cara menggunakan seluruh fitur **Rakit** baik melalui antarmuka desktop (GUI) maupun baris perintah (CLI).

### 1. Persiapan & Dependensi Opsional

Rakit adalah satu binary tunggal (`rakit.exe` di Windows, `rakit` di macOS/Linux). Untuk berjalan, Rakit membutuhkan **ADB** dan dapat memanfaatkan beberapa tool eksternal opsional jika tersedia di `PATH` atau folder `tools/` di sebelah executable:

| Tool | Fungsi di Rakit | Wajib? |
| --- | --- | --- |
| `adb` (Android Platform-Tools) | Komunikasi perangkat, install, logcat, file, dll. | **Wajib** (bisa diunduh dari tab Doctor) |
| `scrcpy` | Tombol **Mirror** layar perangkat secara *real-time* | Opsional |
| `aapt2` (Android SDK `build-tools`) | Tombol **Inspeksi APK** (metadata lokal) | Opsional |
| `jadx-gui` / `jadx` | **Buka di JADX-GUI** & **Decompile (jadx)** ke Java | Opsional |
| `apktool` (`apktool.jar` / `apktool`) | **Decompile (apktool)** ke Smali & resources | Opsional |

> **Catatan Windows:** Saat `rakit.exe` dibuka langsung (double-click), aplikasi berjalan tanpa jendela CMD berkedip. Saat dipanggil dari PowerShell/CMD dengan argumen (mis. `rakit devices`), output tetap tampil di terminal tersebut.

### 2. Panduan Antarmuka Desktop (GUI)

#### A. Top Bar, Bahasa & Shortcut Global
- **Pemilih `--serial`**: Pilih `Auto` (otomatis jika hanya 1 perangkat terhubung) atau pilih perangkat spesifik jika lebih dari 1 perangkat tersambung.
- **Tombol `ID` / `EN`**: Mengganti bahasa seluruh antarmuka antara Bahasa Indonesia dan Bahasa Inggris secara langsung (tersimpan di `config.cfg`).
- **Indikator Status ADB**: Titik hijau menandakan `adb` terdeteksi dan versi tampil di sampingnya.
- **Shortcut Keyboard**:
  - `Ctrl+K` — Buka **Command Palette** untuk lompat cepat antar tab atau refresh perangkat.
  - `Ctrl+R` — Refresh data pada tab yang sedang aktif.
  - `Ctrl+S` — Ambil screenshot cepat dari perangkat aktif.
  - `Ctrl+L` — Bersihkan isi **Logcat** (saat berada di tab Logcat).
  - `Ctrl+1` s/d `Ctrl+8` — Pindah cepat ke tab **Perangkat** (`1`), **Pasang APK** (`2`), **Aplikasi** (`3`), **Logcat** (`4`), **Berkas** (`5`), **Alat** (`6`), **Doctor** (`7`), **Bantuan** (`8`).
  - `Ctrl+Tab` / `Ctrl+Shift+Tab` — Berpindah ke tab berikutnya / sebelumnya.

#### B. Tab 1 — Perangkat (`Ctrl+1`)
1. **Daftar Perangkat**:
   - Memindai perangkat otomatis setiap 3 detik dengan ikon tipe (**Mobile**, **Tablet**, **Android TV**, **Wear OS**, **Emulator**) dan status (`device`, `unauthorized`, `offline`).
   - **Pakai / Dipakai \***: Memilih perangkat sebagai target `--serial`. Klik ulang **Dipakai \*** untuk menonaktifkan kembali ke mode `Auto`.
   - **Mirror**: Membuka `scrcpy -s <SERIAL>` (aktif jika `scrcpy` ada di `PATH`).
   - **Logcat**: Langsung berpindah ke tab Logcat dengan perangkat tersebut terpilih.
   - **Tangkapan Layar**: Mengambil layar perangkat (`screencap -p`) dan menyimpan ke `.png`.
   - **Rekam**: Merekam layar perangkat ke `.mp4` (`screenrecord`). Klik **Hentikan** untuk menghentikan rekaman dan mengunduhnya ke komputer.
2. **Info Detail Perangkat**:
   - Menampilkan Model, versi Android & API level, arsitektur ABI, resolusi & densitas layar, IP Wi-Fi, dan persentase baterai.
   - **Buat Bugreport**: Menyimpan `adb bugreport` lengkap ke berkas `.zip`.
   - **Tutup**: Menyembunyikan kartu detail (bisa dimunculkan kembali lewat tombol `+ Tampilkan Info Detail Perangkat`).
3. **Wireless ADB (Wi-Fi)**:
   - **Pindai Jaringan**: Mencari perangkat Wireless ADB lewat `adb mdns services`, kueri mDNS langsung (`224.0.0.251:5353`), pemindaian subnet lokal port `5555`, dan pengecekan alamat di riwayat.
   - **Pairing** (Android 11+): Aktifkan *Wireless Debugging* di HP → pilih *Pair device with pairing code* → masukkan `IP:Port` pairing dan kode 6 digit → klik **Pasangkan**.
   - **Connect**: Masukkan `IP:Port` koneksi (atau pilih dari **Riwayat**) → klik **Sambungkan**.
4. **Android Emulator (AVD)**:
   - Menampilkan daftar AVD yang terpasang (`emulator -list-avds`) beserta opsi **Cold Boot** dan tombol **Jalankan**.

#### C. Tab 2 — Pasang APK (`Ctrl+2`)
1. **Pasang APK Tunggal**:
   - *Drag & drop* berkas `.apk` langsung ke jendela Rakit, atau klik **Pilih APK...**, atau pilih dari daftar **APK Terakhir**.
   - Opsi: `-d` (*izinkan downgrade*) dan `-g` (*berikan semua izin runtime otomatis*).
   - Jika terjadi perbedaan tanda tangan (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`), Rakit menampilkan pesan asli ADB dan **tidak menghapus aplikasi lama secara otomatis** agar data lokal tetap aman.
2. **Inspeksi APK & Split APKs**:
   - **Inspeksi APK**: Membaca `package`, `versionName`, `versionCode`, `minSdk`, dan `targetSdk` menggunakan `aapt2`.
   - **Isi APK**: Membaca struktur arsip `.apk` secara langsung (total file, `classes*.dex`, ABI `lib/`, serta daftar file dengan filter pencarian).
   - **Split APKs (`install-multiple`)**: Klik **Pilih Banyak APK...** lalu **Pasang Split APKs**.
3. **Reverse / Decompile APK**:
   - Bisa memakai APK lokal di atas, **atau** pilih langsung aplikasi dari HP pada baris **Dari App Hape** → klik **Ambil & Muat APK**.
   - Anda dapat melihat **Isi APK**, mengekstraknya lewat **Ekstrak Isi APK (ZIP)...**, membukanya di **Buka di JADX-GUI**, atau melakukan dekompilasi ke folder dengan **Decompile (jadx)** / **Decompile (apktool)**.

#### D. Tab 3 — Aplikasi (`Ctrl+3`)
- Menampilkan aplikasi pihak ketiga (`-3`), atau centang ulang untuk menyertakan aplikasi sistem.
- Aksi per aplikasi: **Info** (`versionName`, `versionCode`, `targetSdk`, & **Izinkan / Cabut** izin runtime), **Logcat**, **Ekstrak APK**, **Buka**, **Hentikan**, **Hapus Data**, dan **Hapus** (konfirmasi dua klik).

#### E. Tab 4 — Logcat (`Ctrl+4`)
- **Pilih App**: Dropdown dengan kotak filter ketik dari daftar aplikasi di perangkat.
- **Buka App**: Menjalankan aplikasi yang dipilih di perangkat langsung dari tab Logcat.
- **Semua Proses**: Mengalirkan seluruh log sistem (`logcat -v threadtime`) tanpa terkunci ke satu PID.
- **PID Otomatis** & **Gulir Otomatis**, filter level `V / D / I / W / E`, **Hanya Crash**, filter teks & **Regex**, serta **Salin** / **Simpan...**.

#### F. Tab 5 — Berkas (`Ctrl+5`)
- Menjelajahi sistem berkas perangkat (default `/sdcard`, dengan tombol cepat `/sdcard`, `/sdcard/Download`, `/sdcard/Pictures`, dan `< Naik`).
- **App Data (`run-as`)**: masukkan package app *debuggable* lalu klik `root`, `shared_prefs`, atau `databases` untuk melihat dan mengunduh file data internal aplikasi tanpa root.
- Mendukung **drag & drop** file langsung ke tab Berkas untuk mengunggah (`adb push`), **Unggah File...**, **Unduh** (`adb pull`), dan **Hapus** (konfirmasi dua klik).

#### G. Tab 6 — Alat (`Ctrl+6`)
- **Port Forwarding** (`adb reverse` / `adb forward`) dengan preset `:8080`, `:8081`, `:3000`.
- **Deep Link & Intent Tester** (`am start -W`) dengan **riwayat 5 URI terakhir**.
- **Kirim Teks ke Perangkat** (`adb shell input text`), **Developer Toggles** (Dark Mode, Animasi `0x`/`1x`, Layout Bounds, Wi-Fi, Mobile Data), serta **Simulasi Baterai** (`0%–100%`, `Unplug`, `Reset`).

#### H. Tab 7 — Doctor (`Ctrl+7`)
- Memeriksa lokasi `adb`, versi, dan status server ADB, dilengkapi tombol **Restart Server ADB**, **Unduh Platform-Tools (ZIP)**, dan pemilih `adb` manual.

### 3. Panduan CLI Lengkap

```powershell
rakit doctor
rakit devices
rakit info
rakit apps [--all]
rakit install [-d] [-g] <FILE.APK>
rakit extract <APPLICATION_ID> [OUT.APK]
rakit logs <APPLICATION_ID>
rakit pair <ADDR> <CODE>
rakit connect <ADDR>
rakit screenshot [OUT.PNG]
rakit deeplink <URI> [-p <PACKAGE>]
```
> Opsi global `-s, --serial <SERIAL>` dapat diletakkan sebelum atau sesudah subperintah.

### 4. Konfigurasi Lokal & Troubleshooting
- **Lokasi config**: `%APPDATA%\rakit\config.cfg` (Windows) atau `~/.config/rakit/config.cfg` (macOS/Linux).
- **Perangkat `unauthorized`**: Buka kunci layar HP lalu setujui dialog *Allow USB debugging*.
- **Scan Network tidak menemukan HP**: Pastikan PC dan HP di Wi-Fi yang sama, *Wireless Debugging* aktif, dan Windows Firewall mengizinkan `rakit.exe`. Jika router memblokir multicast mDNS, sambungkan sekali via `IP:Port` agar tersimpan di **Riwayat**.

---

## English

This document explains how to use all **Rakit** features through both the desktop GUI and the command-line interface (CLI).

### 1. Setup & Optional Dependencies

Rakit ships as a single binary (`rakit.exe` on Windows, `rakit` on macOS/Linux). It requires **ADB** and automatically detects optional external tools in `PATH` or in a `tools/` folder next to the executable:

| Tool | Purpose in Rakit | Required? |
| --- | --- | --- |
| `adb` (Android Platform-Tools) | Device communication, install, logcat, files, etc. | **Required** (downloadable from Doctor tab) |
| `scrcpy` | Real-time device screen **Mirror** button | Optional |
| `aapt2` (Android SDK `build-tools`) | **Inspect APK** button (local APK metadata) | Optional |
| `jadx-gui` / `jadx` | **Open in JADX-GUI** & **Decompile (jadx)** to Java | Optional |
| `apktool` (`apktool.jar` / `apktool`) | **Decompile (apktool)** to Smali & resources | Optional |

> **Windows Note:** Double-clicking `rakit.exe` launches the GUI without opening a CMD window. When invoked from PowerShell/CMD with CLI arguments (e.g. `rakit devices`), output still prints to the calling terminal.

### 2. Desktop GUI Guide

#### A. Top Bar, Language & Global Shortcuts
- **`--serial` Picker**: Choose `Auto` (automatic when 1 device is connected) or select a specific target when multiple devices are attached.
- **`ID` / `EN` Button**: Switches the entire UI between Indonesian and English immediately (persisted in `config.cfg`).
- **ADB Status Indicator**: Green dot shows `adb` is detected along with its version.
- **Keyboard Shortcuts**:
  - `Ctrl+K` — Open the **Command Palette** to jump between tabs or refresh devices.
  - `Ctrl+R` — Refresh data in the active tab.
  - `Ctrl+S` — Quick screenshot of the active device.
  - `Ctrl+L` — Clear **Logcat** output (when on the Logcat tab).
  - `Ctrl+1`–`Ctrl+8` — Switch directly to **Devices** (`1`), **Install APK** (`2`), **Apps** (`3`), **Logcat** (`4`), **Files** (`5`), **Tools** (`6`), **Doctor** (`7`), **Help** (`8`).
  - `Ctrl+Tab` / `Ctrl+Shift+Tab` — Cycle to the next / previous tab.

#### B. Tab 1 — Devices (`Ctrl+1`)
1. **Device List**:
   - Auto-polls every 3 seconds with form-factor vector icons (**Mobile**, **Tablet**, **Android TV**, **Wear OS**, **Emulator**) and status (`device`, `unauthorized`, `offline`).
   - **Use / Active \***: Select the device for `--serial`. Click **Active \*** again to return to `Auto`.
   - **Mirror**: Launches `scrcpy -s <SERIAL>` (enabled when `scrcpy` is in `PATH`).
   - **Logcat**: Switches to the Logcat tab with this device selected.
   - **Screenshot**: Captures the device screen (`screencap -p`) to `.png`.
   - **Record**: Records the device screen to `.mp4` (`screenrecord`). Click **Stop** to finalize and pull the recording.
2. **Device Details**:
   - Displays Model, Android & API level, ABI, screen resolution & density, Wi-Fi IP, and battery level.
   - **Create Bugreport**: Saves a full `adb bugreport` to a `.zip` archive.
   - **Hide**: Collapses the details card (restore anytime via `+ Show Device Details`).
3. **Wireless ADB (Wi-Fi)**:
   - **Scan Network**: Discovers Wireless ADB devices using `adb mdns services`, direct mDNS queries (`224.0.0.251:5353`), local subnet port `5555` probing, and saved history checks.
   - **Pairing** (Android 11+): Enable *Wireless Debugging* on your phone → choose *Pair device with pairing code* → enter pairing `IP:Port` and 6-digit code → click **Pair**.
   - **Connect**: Enter connection `IP:Port` (or pick from **Recent**) → click **Connect**.
4. **Android Emulator (AVD)**:
   - Lists installed AVDs (`emulator -list-avds`) with a **Cold Boot** option and **Start** button.

#### C. Tab 2 — Install APK (`Ctrl+2`)
1. **Single APK Install**:
   - Drag & drop an `.apk` file onto the window, click **Choose APK...**, or pick from **Recent APKs**.
   - Options: `-d` (allow downgrade) and `-g` (grant all runtime permissions).
   - On signature mismatch (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`), Rakit displays the original ADB error and **never uninstalls automatically**, keeping local app data safe.
2. **APK Inspector & Split APKs**:
   - **Inspect APK**: Reads `package`, `versionName`, `versionCode`, `minSdk`, and `targetSdk` via `aapt2`.
   - **APK Contents**: Reads the `.apk` ZIP structure directly (file count, `classes*.dex`, `lib/` ABIs, and searchable file list).
   - **Split APKs (`install-multiple`)**: Click **Choose Multiple APKs...** then **Install Split APKs**.
3. **Reverse / Decompile APK**:
   - Use a local `.apk` or select an installed app under **From Device App** → click **Pull & Load APK**.
   - View **APK Contents**, extract raw files via **Extract APK Contents (ZIP)...**, open in **Open in JADX-GUI**, or decompile to a folder with **Decompile (jadx)** / **Decompile (apktool)**.

#### D. Tab 3 — Apps (`Ctrl+3`)
- Lists third-party apps (`-3`), or uncheck to include system packages.
- Actions per package: **Info** (`versionName`, `versionCode`, `targetSdk`, & **Grant / Revoke** runtime permissions), **Logcat**, **Extract APK**, **Launch**, **Stop**, **Clear**, and **Uninstall** (two-click confirmation).

#### E. Tab 4 — Logcat (`Ctrl+4`)
- **Pick App**: Searchable dropdown populated from installed device packages.
- **Launch App**: Starts the selected app on the device directly from the Logcat tab.
- **All-Process**: Streams system-wide `logcat -v threadtime` without locking to a single PID.
- **Auto-PID**, **Auto-scroll**, `V / D / I / W / E` level toggles, **Crashes Only**, substring & **Regex** filters, plus **Copy** / **Save...**.

#### F. Tab 5 — Files (`Ctrl+5`)
- Browse device storage (defaults to `/sdcard`, with quick shortcuts `/sdcard`, `/sdcard/Download`, `/sdcard/Pictures`, and `< Up`).
- **App Data (`run-as`)**: enter a debuggable app package and click `root`, `shared_prefs`, or `databases` to inspect and download internal app files without root.
- Supports **drag & drop** file upload (`adb push`), **Upload File...**, **Download** (`adb pull`), and **Delete** (two-click confirmation).

#### G. Tab 6 — Tools (`Ctrl+6`)
- **Port Forwarding** (`adb reverse` / `adb forward`) with `:8080`, `:8081`, `:3000` presets.
- **Deep Link & Intent Tester** (`am start -W`) with **recent 5-URI history**.
- **Send Text to Device** (`adb shell input text`), **Developer Toggles** (Dark Mode, Animation Scale `0x`/`1x`, Layout Bounds, Wi-Fi, Mobile Data), and **Battery Simulation** (`0%–100%`, `Unplug`, `Reset`).

#### H. Tab 7 — Doctor (`Ctrl+7`)
- Verifies `adb` path, version, and ADB server status, with **Restart ADB Server**, **Download Platform-Tools (ZIP)**, and manual `adb` file picker.

### 3. Complete CLI Reference

```powershell
rakit doctor
rakit devices
rakit info
rakit apps [--all]
rakit install [-d] [-g] <FILE.APK>
rakit extract <APPLICATION_ID> [OUT.APK]
rakit logs <APPLICATION_ID>
rakit pair <ADDR> <CODE>
rakit connect <ADDR>
rakit screenshot [OUT.PNG]
rakit deeplink <URI> [-p <PACKAGE>]
```
> Global option `-s, --serial <SERIAL>` can be placed before or after any subcommand.

### 4. Local Config & Troubleshooting
- **Config location**: `%APPDATA%\rakit\config.cfg` (Windows) or `~/.config/rakit/config.cfg` (macOS/Linux).
- **`unauthorized` device**: Unlock your phone screen and approve the *Allow USB debugging* prompt.
- **Scan Network finds no devices**: Ensure PC and phone are on the same Wi-Fi network, *Wireless Debugging* is enabled, and Windows Firewall allows `rakit.exe`. If your router blocks mDNS multicast, connect once via `IP:Port` to save it in **Recent**.
