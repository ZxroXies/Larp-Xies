use crate::paths::Paths;
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::path::Path;
use std::time::UNIX_EPOCH;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const ICON_LANGUAGE: u16 = 1033;
const ICON_SIZE: u32 = 256;
const ICON_ID: u16 = 1;
const EMBEDDED_LOGO: &[u8] = include_bytes!("../assets/xeis-full.png");

pub fn ensure_for_build(paths: &Paths) -> Result<Option<String>, String> {
    let exe = paths.test_dir.join("bin/larp.exe");
    if !exe.is_file() {
        return Ok(None);
    }
    let logo_path = (!paths.assets_dir.as_os_str().is_empty())
        .then(|| paths.assets_dir.join("logos/full_size_logo.png"))
        .filter(|path| path.is_file());
    let logo = match logo_path {
        Some(path) => std::fs::read(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?,
        None => EMBEDDED_LOGO.to_vec(),
    };
    let logo_hash = format!("{:x}", Sha256::digest(&logo));
    let stamp_path = exe.with_extension("exe.xeis-icon");
    if stamp_matches(&stamp_path, &exe, &logo_hash) {
        return Ok(None);
    }

    let backup = exe.with_extension("exe.xeis-backup");
    if !backup.is_file() {
        std::fs::copy(&exe, &backup)
            .map_err(|e| format!("cannot back up {}: {e}", exe.display()))?;
    }

    apply_icon(&exe, &logo)?;
    let stamp = build_stamp(&exe, &logo_hash);
    if let Some(stamp) = stamp {
        let _ = std::fs::write(&stamp_path, stamp);
    }
    Ok(Some("Build icon updated for bin/larp.exe.".to_owned()))
}

fn stamp_matches(stamp_path: &Path, exe: &Path, logo_hash: &str) -> bool {
    let Some(expected) = build_stamp(exe, logo_hash) else {
        return false;
    };
    std::fs::read_to_string(stamp_path)
        .map(|text| text.trim() == expected.trim())
        .unwrap_or(false)
}

fn build_stamp(exe: &Path, logo_hash: &str) -> Option<String> {
    let metadata = std::fs::metadata(exe).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{logo_hash} {} {}\n", metadata.len(), modified))
}

fn icon_payload(logo: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    let image = image::load_from_memory(logo).map_err(|e| format!("cannot read the logo: {e}"))?;
    let resized = image::imageops::resize(
        &image.to_rgba8(),
        ICON_SIZE,
        ICON_SIZE,
        image::imageops::FilterType::Lanczos3,
    );
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(resized)
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("cannot make the icon PNG: {e}"))?;
    let png = png.into_inner();

    let mut entry = Vec::with_capacity(16);
    // 0 width and height mean 256 pixels in an ICO directory.
    entry.extend([0, 0, 0, 0]);
    entry.extend(1u16.to_le_bytes());
    entry.extend(32u16.to_le_bytes());
    entry.extend((png.len() as u32).to_le_bytes());
    entry.extend(ICON_ID.to_le_bytes());

    let mut group = Vec::with_capacity(22);
    group.extend([0, 0, 1, 0, 1, 0]);
    group.extend(entry);
    Ok((png, group))
}

#[cfg(windows)]
fn apply_icon(exe: &Path, logo: &[u8]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::winbase::{
        BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
    };

    let (image, group) = icon_payload(logo)?;
    let path: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = BeginUpdateResourceW(path.as_ptr(), 0);
        if handle.is_null() {
            return Err(format!(
                "cannot open {} for update: {}",
                exe.display(),
                std::io::Error::last_os_error()
            ));
        }
        let image_ok = UpdateResourceW(
            handle,
            RT_ICON as usize as *const u16,
            ICON_ID as usize as *const u16,
            ICON_LANGUAGE,
            image.as_ptr() as *mut _,
            image.len() as u32,
        );
        let group_ok = image_ok != 0
            && UpdateResourceW(
                handle,
                RT_GROUP_ICON as usize as *const u16,
                ICON_ID as usize as *const u16,
                ICON_LANGUAGE,
                group.as_ptr() as *mut _,
                group.len() as u32,
            ) != 0;
        if !group_ok {
            let error = std::io::Error::last_os_error();
            EndUpdateResourceW(handle, 1);
            return Err(format!("cannot update the icon resource: {error}"));
        }
        if EndUpdateResourceW(handle, 0) == 0 {
            return Err(format!(
                "cannot save the icon resource: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn apply_icon(_exe: &Path, _logo: &[u8]) -> Result<(), String> {
    Err("icon update is only available on Windows".to_owned())
}
