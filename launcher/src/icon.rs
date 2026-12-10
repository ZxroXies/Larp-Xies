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

pub fn ensure_for_build(paths: &Paths) -> Result<Option<String>, String> {
    let exe = paths.test_dir.join("bin/larp.exe");
    if !exe.is_file() {
        return Ok(None);
    }
    let logo = paths.assets_dir.join("logos/symbol_logo.png");
    if !logo.is_file() {
        return Err("logos/symbol_logo.png was not found".to_owned());
    }
    let stamp_path = exe.with_extension("exe.xeis-icon");
    if stamp_matches(&stamp_path, &exe, &logo) {
        return Ok(None);
    }

    let backup = exe.with_extension("exe.xeis-backup");
    if !backup.is_file() {
        std::fs::copy(&exe, &backup)
            .map_err(|e| format!("cannot back up {}: {e}", exe.display()))?;
    }

    apply_icon(&exe, &logo)?;
    let stamp = build_stamp(&exe, &logo);
    if let Some(stamp) = stamp {
        let _ = std::fs::write(&stamp_path, stamp);
    }
    Ok(Some("Build icon updated for bin/larp.exe.".to_owned()))
}

fn stamp_matches(stamp_path: &Path, exe: &Path, logo: &Path) -> bool {
    let Some(expected) = build_stamp(exe, logo) else {
        return false;
    };
    std::fs::read_to_string(stamp_path)
        .map(|text| text.trim() == expected.trim())
        .unwrap_or(false)
}

fn build_stamp(exe: &Path, logo: &Path) -> Option<String> {
    let metadata = std::fs::metadata(exe).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let hash = sha256_file(logo)?;
    Some(format!("{hash} {} {}\n", metadata.len(), modified))
}

fn sha256_file(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let digest = Sha256::digest(bytes);
    Some(format!("{digest:x}"))
}

fn icon_payload(logo: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    let image = image::open(logo).map_err(|e| format!("cannot read the logo: {e}"))?;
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
fn apply_icon(exe: &Path, logo: &Path) -> Result<(), String> {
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
fn apply_icon(_exe: &Path, _logo: &Path) -> Result<(), String> {
    Err("icon update is only available on Windows".to_owned())
}
