use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RakitError {
    #[error("ADB tidak ditemukan di PATH, ANDROID_HOME, maupun folder SDK umum.\nUnduh Android SDK Platform-Tools di: https://developer.android.com/tools/releases/platform-tools")]
    AdbNotFound,

    #[error("Gagal menjalankan ADB ({0}): {1}")]
    AdbExec(String, #[source] std::io::Error),

    #[error("Perintah ADB gagal ({context}):\n{detail}")]
    AdbCommandFailed { context: String, detail: String },

    #[error("Tidak ada perangkat Android yang terdeteksi.\nNyalakan emulator, atau periksa kabel USB dan pastikan USB debugging sudah aktif di ponsel.")]
    NoDevices,

    #[error("Perangkat '{serial}' tidak ditemukan.\nJalankan `rakit devices` untuk melihat daftar perangkat yang terhubung.")]
    DeviceNotFound { serial: String },

    #[error("Perangkat '{serial}' belum diizinkan (unauthorized).\nBuka kunci layar ponsel Anda lalu setujui dialog 'Izinkan USB debugging?'.")]
    DeviceUnauthorized { serial: String },

    #[error("Perangkat '{serial}' sedang offline.\nCabut lalu sambungkan ulang kabel USB, atau restart emulator/ADB.")]
    DeviceOffline { serial: String },

    #[error("Perangkat '{serial}' belum siap (status: {state}).")]
    DeviceNotReady { serial: String, state: String },

    #[error("Terdeteksi {count} perangkat. Tentukan perangkat dengan `--serial`:\n{listing}\n\nContoh:\n  {example}")]
    MultipleDevices {
        count: usize,
        listing: String,
        example: String,
    },

    #[error("Berkas APK tidak ditemukan: {}", .0.display())]
    ApkNotFound(PathBuf),

    #[error("Path bukan berkas yang valid: {}", .0.display())]
    InvalidApkPath(PathBuf),

    #[error("Pemasangan APK gagal karena tanda tangan (signature) aplikasi berbeda dengan yang sudah terpasang.\nAlasan ADB: {reason}\n\nAplikasi yang sudah ada TIDAK dihapus otomatis agar data lokal Anda tidak hilang. Jika memang ingin menimpa, hapus aplikasi secara manual terlebih dahulu.")]
    SignatureMismatch { reason: String },

    #[error("Perangkat '{serial}' tidak mendukung perintah `pidof` atau `logcat --pid`.\nDetail: {detail}")]
    UnsupportedDeviceLogcat { serial: String, detail: String },

    #[error("Aplikasi '{app_id}' belum berjalan di perangkat '{serial}'.\nBuka aplikasi tersebut di perangkat terlebih dahulu, lalu jalankan ulang perintah ini.\n(Catatan: jika proses aplikasi dimulai ulang nanti, jalankan ulang `rakit logs` karena PID bisa berubah.)")]
    AppNotRunning { app_id: String, serial: String },
}
