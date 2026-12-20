use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::RakitError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApkZipEntry {
    pub name: String,
    pub compressed_size: u32,
    pub uncompressed_size: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApkZipSummary {
    pub total_entries: usize,
    pub dex_files: Vec<String>,
    pub native_abis: Vec<String>,
    pub entries: Vec<ApkZipEntry>,
}

fn read_u16_le(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Mem-parsing Central Directory arsip ZIP/APK tanpa dependensi eksternal.
pub fn parse_zip_central_directory(data: &[u8]) -> Result<ApkZipSummary, String> {
    if data.len() < 22 {
        return Err("Berkas terlalu kecil untuk format ZIP/APK.".to_string());
    }

    let search_start = data.len().saturating_sub(22 + 65535);
    let mut eocd_pos = None;
    let mut i = data.len() - 22;
    loop {
        if data[i..i + 4] == [0x50, 0x4B, 0x05, 0x06] {
            eocd_pos = Some(i);
            break;
        }
        if i <= search_start {
            break;
        }
        i -= 1;
    }

    let eocd = eocd_pos.ok_or_else(|| "Signature End of Central Directory (EOCD) tidak ditemukan.".to_string())?;
    let total_entries = read_u16_le(data, eocd + 10).ok_or("EOCD korup")? as usize;
    let cd_offset = read_u32_le(data, eocd + 16).ok_or("EOCD korup")? as usize;

    if cd_offset >= data.len() {
        return Err("Offset Central Directory di luar ukuran berkas.".to_string());
    }

    let mut pos = cd_offset;
    let mut entries = Vec::with_capacity(total_entries.min(4096));
    let mut dex_files = Vec::new();
    let mut abis = BTreeSet::new();

    for _ in 0..total_entries {
        if pos + 46 > data.len() || data[pos..pos + 4] != [0x50, 0x4B, 0x01, 0x02] {
            break;
        }
        let compressed_size = read_u32_le(data, pos + 20).unwrap_or(0);
        let uncompressed_size = read_u32_le(data, pos + 24).unwrap_or(0);
        let name_len = read_u16_le(data, pos + 28).unwrap_or(0) as usize;
        let extra_len = read_u16_le(data, pos + 30).unwrap_or(0) as usize;
        let comment_len = read_u16_le(data, pos + 32).unwrap_or(0) as usize;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end > data.len() {
            break;
        }
        let name = String::from_utf8_lossy(&data[name_start..name_end]).to_string();

        if name.starts_with("classes") && name.ends_with(".dex") && !name.contains('/') {
            dex_files.push(name.clone());
        }
        if let Some(rest) = name.strip_prefix("lib/") {
            if let Some((abi, _)) = rest.split_once('/') {
                if !abi.is_empty() {
                    abis.insert(abi.to_string());
                }
            }
        }

        entries.push(ApkZipEntry {
            name,
            compressed_size,
            uncompressed_size,
        });
        pos = name_end + extra_len + comment_len;
    }

    dex_files.sort();
    Ok(ApkZipSummary {
        total_entries: entries.len(),
        dex_files,
        native_abis: abis.into_iter().collect(),
        entries,
    })
}

pub fn inspect_apk_contents(apk: &Path) -> Result<ApkZipSummary, RakitError> {
    let data = fs::read(apk).map_err(|e| RakitError::AdbCommandFailed {
        context: format!("membaca berkas {}", apk.display()),
        detail: e.to_string(),
    })?;
    parse_zip_central_directory(&data).map_err(|detail| RakitError::AdbCommandFailed {
        context: format!("memeriksa isi APK {}", apk.display()),
        detail,
    })
}

fn extra_tool_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(base) = exe.parent() {
            dirs.push(base.join("tools").join("jadx").join("bin"));
            dirs.push(base.join("jadx").join("bin"));
            dirs.push(base.join("tools").join("apktool"));
            dirs.push(base.join("apktool"));
            dirs.push(base.join("tools"));
            dirs.push(base.to_path_buf());
        }
    }
    if let Ok(cwd) = env::current_dir() {
        dirs.push(cwd.join("tools").join("jadx").join("bin"));
        dirs.push(cwd.join("tools").join("apktool"));
        dirs.push(cwd.join("tools"));
    }
    dirs
}

pub fn find_tool_in_path(candidates: &[&str]) -> Option<PathBuf> {
    for dir in extra_tool_dirs() {
        for name in candidates {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        for name in candidates {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_jadx_gui() -> Option<PathBuf> {
    if cfg!(windows) {
        find_tool_in_path(&["jadx-gui.bat", "jadx-gui.exe", "jadx-gui.cmd"])
    } else {
        find_tool_in_path(&["jadx-gui"])
    }
}

pub fn find_jadx_cli() -> Option<PathBuf> {
    if cfg!(windows) {
        find_tool_in_path(&["jadx.bat", "jadx.exe", "jadx.cmd"])
    } else {
        find_tool_in_path(&["jadx"])
    }
}

pub fn find_apktool() -> Option<PathBuf> {
    let script = if cfg!(windows) {
        find_tool_in_path(&["apktool.bat", "apktool.exe", "apktool.cmd", "apktool.jar"])
    } else {
        find_tool_in_path(&["apktool", "apktool.jar"])
    };
    if script.is_some() {
        return script;
    }
    for dir in extra_tool_dirs() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with("apktool") && name.ends_with(".jar") && p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn new_tool_cmd(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

pub fn launch_jadx_gui(jadx_gui: &Path, apk: &Path) -> Result<(), RakitError> {
    let mut cmd = new_tool_cmd(jadx_gui);
    cmd.arg(apk)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|e| RakitError::AdbExec("jadx-gui".to_string(), e))?;
    Ok(())
}

pub fn decompile_with_apktool(
    apktool: &Path,
    apk: &Path,
    out_dir: &Path,
) -> Result<String, RakitError> {
    let is_jar = apktool
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("jar"))
        .unwrap_or(false);

    let out = if is_jar {
        new_tool_cmd(Path::new("java"))
            .args([
                "-jar",
                &apktool.to_string_lossy(),
                "d",
                "-f",
                &apk.to_string_lossy(),
                "-o",
                &out_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| RakitError::AdbExec("java -jar apktool".to_string(), e))?
    } else {
        new_tool_cmd(apktool)
            .args([
                "d",
                "-f",
                &apk.to_string_lossy(),
                "-o",
                &out_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| RakitError::AdbExec("apktool".to_string(), e))?
    };

    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        return Err(RakitError::AdbCommandFailed {
            context: "decompile dengan apktool".to_string(),
            detail: combined.trim().to_string(),
        });
    }
    Ok(format!(
        "Apktool selesai: {} -> {}",
        apk.display(),
        out_dir.display()
    ))
}

pub fn decompile_with_jadx(
    jadx: &Path,
    apk: &Path,
    out_dir: &Path,
) -> Result<String, RakitError> {
    let out = new_tool_cmd(jadx)
        .args(["-d", &out_dir.to_string_lossy(), &apk.to_string_lossy()])
        .output()
        .map_err(|e| RakitError::AdbExec("jadx".to_string(), e))?;

    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        return Err(RakitError::AdbCommandFailed {
            context: "decompile dengan jadx".to_string(),
            detail: combined.trim().to_string(),
        });
    }
    Ok(format!(
        "JADX selesai: {} -> {}",
        apk.display(),
        out_dir.display()
    ))
}

pub fn extract_apk_to_dir(apk: &Path, out_dir: &Path) -> Result<String, RakitError> {
    fs::create_dir_all(out_dir).map_err(|e| RakitError::AdbCommandFailed {
        context: format!("membuat folder {}", out_dir.display()),
        detail: e.to_string(),
    })?;

    let out = if cfg!(windows) {
        new_tool_cmd(Path::new("tar"))
            .args([
                "-xf",
                &apk.to_string_lossy(),
                "-C",
                &out_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| RakitError::AdbExec("tar".to_string(), e))?
    } else {
        new_tool_cmd(Path::new("unzip"))
            .args([
                "-o",
                "-q",
                &apk.to_string_lossy(),
                "-d",
                &out_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| RakitError::AdbExec("unzip".to_string(), e))?
    };

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(RakitError::AdbCommandFailed {
            context: "mengekstrak isi APK".to_string(),
            detail: stderr,
        });
    }
    Ok(format!(
        "Isi APK diekstrak: {} -> {}",
        apk.display(),
        out_dir.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::parse_zip_central_directory;

    #[test]
    fn parses_synthetic_apk_zip_central_directory() {
        let mut buf = Vec::new();
        let cd_offset = buf.len() as u32;

        let entries = [
            ("classes.dex", 100u32, 200u32),
            ("lib/arm64-v8a/libnative.so", 500u32, 1000u32),
            ("AndroidManifest.xml", 50u32, 120u32),
        ];

        for (name, csize, usize_) in entries {
            buf.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]); // CD signature
            buf.extend_from_slice(&[20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            buf.extend_from_slice(&csize.to_le_bytes());
            buf.extend_from_slice(&usize_.to_le_bytes());
            buf.extend_from_slice(&(name.len() as u16).to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&[0; 12]);
            buf.extend_from_slice(name.as_bytes());
        }

        let cd_size = (buf.len() as u32) - cd_offset;
        buf.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]); // EOCD signature
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        buf.extend_from_slice(&cd_size.to_le_bytes());
        buf.extend_from_slice(&cd_offset.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());

        let summary = parse_zip_central_directory(&buf).unwrap();
        assert_eq!(summary.total_entries, 3);
        assert_eq!(summary.dex_files, vec!["classes.dex".to_string()]);
        assert_eq!(summary.native_abis, vec!["arm64-v8a".to_string()]);
    }
}
