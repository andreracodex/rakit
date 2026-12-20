# Panduan Penggunaan Lengkap Rakit / Complete Usage Guide

Dokumen ini menjelaskan cara menggunakan seluruh fitur **Rakit** baik melalui antarmuka desktop (GUI) maupun baris perintah (CLI).

---

## 1. Persiapan & Dependensi Opsional

Rakit adalah satu binary tunggal (`rakit.exe` di Windows, `rakit` di macOS/Linux). Untuk berjalan, Rakit membutuhkan **ADB** dan dapat memanfaatkan beberapa tool eksternal opsional jika tersedia di `PATH`:

| Tool | Fungsi di Rakit | Wajib? |
| --- | --- | --- |
| `adb` (Android Platform-Tools) | Komunikasi perangkat, install, logcat, file, dll. | **Wajib** (bisa diunduh dari tab Doctor) |
| `scrcpy` | Tombol **Mirror** layar perangkat secara *real-time* | Opsional |
| `aapt2` (Android SDK `build-tools`) | Tombol **Inspeksi APK / Inspect APK** (metadata lokal) | Opsional |
| `jadx-gui` / `jadx` | **Buka di JADX-GUI** & **Decompile (jadx)** ke Java | Opsional |
| `apktool` | **Decompile (apktool)** ke Smali & resources | Opsional |

> **Catatan Windows:** Saat `rakit.exe` dibuka langsung (double-click), aplikasi berjalan tanpa jendela CMD berkedip. Saat dipanggil dari PowerShell/CMD dengan argumen (mis. `rakit devices`), output tetap tampil di terminal tersebut.

---

## 2. Panduan Antarmuka Desktop (GUI)

### A. Top Bar, Bahasa & Shortcut Global
- **Pemilih `--serial`**: Pilih `Auto` (otomatis jika hanya 1 perangkat terhubung) atau pilih perangkat spesifik jika lebih dari 1 perangkat tersambung.
- **Tombol `ID` / `EN`**: Mengganti bahasa seluruh antarmuka antara Bahasa Indonesia dan Bahasa Inggris secara langsung (tersimpan di `config.cfg`).
- **Indikator Status ADB**: Titik hijau menandakan `adb` terdeteksi dan versi tampil di sampingnya.
- **Shortcut Keyboard**:
  - `Ctrl+K` — Buka **Command Palette** untuk lompat cepat antar tab atau refresh perangkat.
  - `Ctrl+R` — Refresh data pada tab yang sedang aktif.
  - `Ctrl+L` — Bersihkan isi **Logcat** (saat berada di tab Logcat).
  - `Ctrl+1` s/d `Ctrl+7` — Pindah cepat ke tab **Perangkat** (`1`), **Pasang APK** (`2`), **Aplikasi** (`3`), **Logcat** (`4`), **Berkas** (`5`), **Alat** (`6`), **Doctor** (`7`).

---

### B. Tab 1 — Perangkat (`Devices`)
1. **Daftar Perangkat**:
   - Memindai perangkat otomatis setiap 3 detik dengan ikon tipe (**Mobile**, **Tablet**, **Android TV**, **Wear OS**, **Emulator**) dan status (`device`, `unauthorized`, `offline`).
   - **Pakai / Active \***: Memilih perangkat sebagai target `--serial`. Klik ulang **Dipakai \* / Active \*** untuk menonaktifkan kembali ke mode `Auto`.
   - **Mirror**: Membuka `scrcpy -s <SERIAL>` (aktif jika `scrcpy` ada di `PATH`).
   - **Logcat**: Langsung berpindah ke tab Logcat dengan perangkat tersebut terpilih.
   - **Tangkapan Layar / Screenshot**: Mengambil layar perangkat (`screencap -p`) dan menyimpan ke `.png`.
   - **Rekam / Record**: Merekam layar perangkat ke `.mp4` (`screenrecord`). Klik **Hentikan / Stop** untuk menghentikan rekaman dan mengunduhnya ke komputer.
2. **Info Detail Perangkat (`Device Details`)**:
   - Menampilkan Model, versi Android & API level, arsitektur ABI, resolusi & densitas layar, IP Wi-Fi, dan persentase baterai.
   - **Buat Bugreport / Create Bugreport**: Menyimpan `adb bugreport` lengkap ke berkas `.zip`.
   - **Tutup / Hide**: Menyembunyikan kartu detail (bisa dimunculkan kembali lewat tombol `+ Tampilkan Info Detail Perangkat`).
3. **Wireless ADB (Wi-Fi)**:
   - **Pindai Jaringan / Scan Network**: Mencari perangkat Wireless ADB lewat `adb mdns services`, kueri mDNS langsung (`224.0.0.251:5353`), pemindaian subnet lokal port `5555`, dan pengecekan alamat di riwayat.
   - **Pairing** (Android 11+): Aktifkan *Wireless Debugging* di HP → pilih *Pair device with pairing code* → masukkan `IP:Port` pairing dan kode 6 digit → klik **Pasangkan / Pair**.
   - **Connect**: Masukkan `IP:Port` koneksi (atau pilih dari **Riwayat / Recent**) → klik **Sambungkan / Connect**.

---

### C. Tab 2 — Pasang APK (`Install APK`)
1. **Pasang APK Tunggal**:
   - *Drag & drop* berkas `.apk` langsung ke jendela Rakit, atau klik **Pilih APK... / Choose APK...**, atau pilih dari daftar **APK Terakhir**.
   - Opsi: `-d` (*izinkan downgrade*) dan `-g` (*berikan semua izin runtime otomatis*).
   - Jika terjadi perbedaan tanda tangan (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`), Rakit menampilkan pesan asli ADB dan **tidak menghapus aplikasi lama secara otomatis** agar data lokal tetap aman.
2. **Inspeksi APK & Split APKs**:
   - **Inspeksi APK / Inspect APK**: Membaca `package`, `versionName`, `versionCode`, `minSdk`, dan `targetSdk` menggunakan `aapt2`.
   - **Isi APK / APK Contents**: Membaca struktur arsip `.apk` secara langsung (total file, `classes*.dex`, ABI `lib/`, serta daftar file dengan filter pencarian).
   - **Split APKs (`install-multiple`)**: Klik **Pilih Banyak APK... / Choose Multiple APKs...** lalu **Pasang Split APKs / Install Split APKs**.
3. **Reverse / Decompile APK**:
   - Bisa memakai APK lokal di atas, **atau** pilih langsung aplikasi dari HP pada baris **Dari App Hape / From Device App** → klik **Ambil & Muat APK / Pull & Load APK**.
   - Setelah termuat, Anda dapat melihat **Isi APK**, membukanya di **JADX-GUI**, atau melakukan dekompilasi ke folder dengan **Decompile (jadx)** / **Decompile (apktool)**.

---

### D. Tab 3 — Aplikasi (`Apps`)
- Menampilkan aplikasi pihak ketiga (`-3`), atau centang ulang untuk menyertakan aplikasi sistem.
- Filter daftar package lewat kotak pencarian.
- Aksi per aplikasi:
  - **Info**: Menampilkan `versionName`, `versionCode`, `targetSdk`, serta daftar **Izin Runtime** dengan tombol **Izinkan / Grant** dan **Cabut / Revoke**.
  - **Logcat**: Langsung membuka tab Logcat dan mulai streaming log aplikasi tersebut.
  - **Ekstrak APK / Extract APK**: Mengunduh `.apk` aplikasi terpasang ke komputer (`pm path` + `adb pull`).
  - **Buka / Launch**, **Hentikan / Stop** (`am force-stop`), **Hapus Data / Clear** (`pm clear`), dan **Hapus / Uninstall** (konfirmasi dua klik).

---

### E. Tab 4 — Logcat
- **Pilih App / Pick App**: Dropdown dengan kotak filter ketik dari daftar aplikasi di perangkat.
- **Buka App / Launch App**: Menjalankan aplikasi yang dipilih di perangkat langsung dari tab Logcat.
- **Semua Proses / All-Process**: Mengalirkan seluruh log sistem (`logcat -v threadtime`) tanpa terkunci ke satu PID.
- **Auto-PID (`PID Otomatis`)**: Otomatis menyambung ke PID baru jika aplikasi crash/restart.
- **Filter & Highlight**:
  - Toggle level `V / D / I / W / E`.
  - Toggle **Hanya Crash / Crashes Only** (menyorot `FATAL EXCEPTION`, `Caused by:`, `SIGSEGV`, `SIGABRT`, `ANR in `).
  - Filter teks biasa atau aktifkan **Regex** (mendukung `^`, `$`, `.`, `*`, `+`, `?`, `|`, `[...]`, `\d`, `\w`, `\s`, `(...)`).
- **Salin / Copy** & **Simpan... / Save...** mengekspor baris log yang lolos filter saat ini.

---

### F. Tab 5 — Berkas (`Files`)
- Menjelajahi sistem berkas perangkat (default `/sdcard`, dengan tombol cepat `/sdcard`, `/sdcard/Download`, `/sdcard/Pictures`, dan **< Naik / < Up**).
- **Unggah File... / Upload File...** (`adb push`) ke direktori yang sedang dibuka.
- **Unduh / Download** (`adb pull`) file ke komputer, atau **Hapus / Delete** (konfirmasi dua klik).

---

### G. Tab 6 — Alat (`Tools`)
- **Port Forwarding (`adb reverse` / `adb forward`)**:
  - `reverse`: perangkat mengakses `localhost` PC (mis. `tcp:8080 -> tcp:8080` untuk API lokal / Metro / Flutter).
  - `forward`: PC mengakses port di perangkat.
  - Tersedia preset cepat `:8080`, `:8081`, `:3000`, serta hapus per aturan atau *Clear All*.
- **Deep Link & Intent Tester**:
  - Mengirim `ACTION_VIEW` URI (mis. `myapp://profile/42`) atau *custom intent* (`action`, `package`, `component`), lengkap dengan **riwayat 5 URI terakhir**.
- **Kirim Teks ke Perangkat (`adb shell input text`)**:
  - Mengetik teks/URL/password panjang ke kolom input yang sedang fokus di perangkat.
- **Developer Toggles & Simulasi**:
  - **Dark Mode** (`On` / `Off`), **Animasi** (`0x` / `1x`), **Layout Bounds** (`Show` / `Hide`), **Wi-Fi** (`Enable` / `Disable`), **Mobile Data** (`Enable` / `Disable`), serta **Simulasi Baterai** (`0%–100%`, `Unplug`, `Reset`).

---

### H. Tab 7 — Doctor
- Memeriksa lokasi `adb`, versi, dan status server ADB, dilengkapi tombol **Restart Server ADB**.
- Jika `adb` belum ditemukan, menyediakan tautan unduh **Platform-Tools (ZIP)** resmi Google dan pemilih berkas `adb.exe` / `adb` manual.

---

## 3. Panduan CLI Lengkap

Format umum:
```powershell
rakit [--serial <SERIAL>] <PERINTAH> [OPSI]
```
> `--serial` / `-s` bersifat global dan dapat diletakkan sebelum maupun sesudah subperintah.

Contoh penggunaan:
```powershell
# Cek ADB & koneksi server
rakit doctor

# Lihat semua perangkat terhubung
rakit devices

# Lihat detail perangkat (model, Android/API, ABI, layar, Wi-Fi IP, baterai)
rakit info
rakit -s 192.168.18.6:35865 info

# Daftar aplikasi pihak ketiga / semua aplikasi
rakit apps
rakit apps --all

# Pasang atau perbarui APK (-d allow downgrade, -g grant permissions)
rakit install app-debug.apk
rakit install -d -g app-release.apk

# Ekstrak APK dari aplikasi yang sudah terpasang
rakit extract com.example.app
rakit extract com.example.app backup.apk

# Stream Logcat berdasarkan application-id
rakit logs com.example.app

# Wireless Debugging (Android 11+)
rakit pair 192.168.1.10:37123 482910
rakit connect 192.168.1.10:5555

# Ambil screenshot
rakit screenshot
rakit screenshot hasil.png

# Kirim deep link ke perangkat
rakit deeplink "myapp://product/42"
rakit deeplink "https://example.com/open" -p com.example.app
```

---

## 4. Konfigurasi Lokal

Pengaturan otomatis disimpan di:
- **Windows**: `%APPDATA%\rakit\config.cfg`
- **macOS / Linux**: `~/.config/rakit/config.cfg`

Menyimpan bahasa (`id`/`en`), path `adb` manual, `app_id` terakhir, alamat Wireless ADB, riwayat 5 APK, riwayat 5 Wireless ADB, riwayat 5 Deep Link, serta preferensi UI.

---

## 5. Troubleshooting

- **Perangkat `unauthorized`**: Buka kunci layar HP, cabut-pasang kabel USB atau matikan-nyalakan *USB Debugging*, lalu setujui dialog *Allow USB debugging*.
- **Scan Network tidak menemukan HP**: Pastikan PC dan HP berada di jaringan Wi-Fi yang sama, *Wireless Debugging* aktif di HP, dan Windows Firewall mengizinkan `rakit.exe` pada jaringan Private. Jika router memblokir multicast mDNS, sambungkan sekali lewat `IP:Port` agar tersimpan di **Riwayat / Recent**.
- **`INSTALL_FAILED_UPDATE_INCOMPATIBLE`**: Signature APK berbeda dengan versi terpasang (mis. debug vs release). Hapus aplikasi lama secara manual terlebih dahulu jika memang ingin menimpa.
- **Lebih dari 1 perangkat terhubung**: Pilih perangkat target lewat dropdown `--serial` di Top Bar (GUI) atau tambahkan `-s <SERIAL>` (CLI).
