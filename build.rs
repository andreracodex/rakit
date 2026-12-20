use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=screen/favicon.ico");
    println!("cargo:rerun-if-changed=screen/android-chrome-192x192.png");
    println!("cargo:rerun-if-changed=screen/rakit-splash.png");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("screen").join("favicon.ico");
    let Ok(ico_bytes) = fs::read(&ico_path) else {
        return;
    };

    let Some(res_bytes) = build_icon_res(&ico_bytes) else {
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("rakit_icon.res");
    if fs::write(&res_path, res_bytes).is_err() {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let res_obj = out_dir.join("rakit_icon.o");
        let windres_bin = find_windres();
        let status = Command::new(&windres_bin)
            .args([
                "-J",
                "res",
                "-O",
                "coff",
                res_path.to_string_lossy().as_ref(),
                res_obj.to_string_lossy().as_ref(),
            ])
            .status();
        if let Ok(st) = status {
            if st.success() && res_obj.is_file() {
                println!("cargo:rustc-link-arg={}", res_obj.display());
            }
        }
    } else if target_env == "msvc" {
        println!("cargo:rustc-link-arg={}", res_path.display());
    }
}

fn find_windres() -> PathBuf {
    for cand in ["windres", "x86_64-w64-mingw32-windres"] {
        if Command::new(cand).arg("--version").output().is_ok() {
            return PathBuf::from(cand);
        }
    }
    PathBuf::from("windres")
}

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8]) {
    let data_size = data.len() as u32;
    let header_size: u32 = 32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // TYPE (ordinal)
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    // NAME (ordinal)
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    // DataVersion (4), MemoryFlags (2), LanguageId (2), Version (4), Characteristics (4)
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x1030u16.to_le_bytes()); // MOVEABLE | PURE | DISCARDABLE
    out.extend_from_slice(&0x0409u16.to_le_bytes()); // en-US
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_icon_res(ico: &[u8]) -> Option<Vec<u8>> {
    if ico.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if count == 0 || ico.len() < 6 + count * 16 {
        return None;
    }

    let mut res = Vec::new();
    // 32-byte empty resource header
    push_res_entry(&mut res, 0, 0, &[]);

    let mut group = Vec::with_capacity(6 + count * 14);
    group.extend_from_slice(&ico[0..6]); // idReserved, idType, idCount

    for idx in 0..count {
        let off = 6 + idx * 16;
        let entry = &ico[off..off + 16];
        let bytes_in_res = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let img_offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        if img_offset + bytes_in_res > ico.len() {
            return None;
        }
        let icon_id = (idx + 1) as u16;
        // RT_ICON = 3
        push_res_entry(&mut res, 3, icon_id, &ico[img_offset..img_offset + bytes_in_res]);

        group.extend_from_slice(&entry[0..12]);
        group.extend_from_slice(&icon_id.to_le_bytes());
    }

    // RT_GROUP_ICON = 14, ID = 1
    push_res_entry(&mut res, 14, 1, &group);
    Some(res)
}
