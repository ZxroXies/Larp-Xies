use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone)]
pub struct SaveInfo {
    pub name: String,
    pub title: String,
    pub autosave: bool,
    pub percent: Option<u8>,
    pub version: u32,
    pub thumb: Option<PathBuf>,
    pub modified: SystemTime,
    pub size: u64,
}

impl SaveInfo {
    pub fn slot(&self) -> &str {
        &self.name
    }
}

/// Reads every committed save under `saves_root` and resolves its mission picture in `thumbs_root`.
pub fn scan(saves_root: &Path, thumbs_root: &Path) -> (Vec<SaveInfo>, Option<String>) {
    if !saves_root.is_dir() {
        return (Vec::new(), None);
    }

    let thumbs = ThumbIndex::new(thumbs_root);
    let mut versions = Vec::new();
    let mut error = None;
    if let Err(read_error) = collect_versions(saves_root, &mut versions) {
        error = Some(format!("Could not read the saves folder: {read_error}"));
    }

    let mut latest: BTreeMap<PathBuf, (u32, PathBuf)> = BTreeMap::new();
    for (version, dir) in versions {
        let Some(parent) = dir.parent().map(Path::to_path_buf) else {
            continue;
        };
        match latest.get(&parent) {
            Some((current, _)) if *current >= version => {}
            _ => {
                latest.insert(parent, (version, dir));
            }
        }
    }

    let mut saves = Vec::new();
    for (_, (version, dir)) in latest {
        if let Some(save) = read_save(&dir, version, &thumbs) {
            saves.push(save);
        }
    }
    saves.sort_by(|a, b| b.modified.cmp(&a.modified));
    (saves, error)
}

fn collect_versions(dir: &Path, out: &mut Vec<(u32, PathBuf)>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(version) = parse_version(&name) {
            if path.join("manifest").is_file() {
                out.push((version, path));
                continue;
            }
        }
        collect_versions(&path, out)?;
    }
    Ok(())
}

fn parse_version(name: &str) -> Option<u32> {
    name.strip_prefix('v')?.parse().ok()
}

fn read_save(dir: &Path, version: u32, thumbs: &ThumbIndex) -> Option<SaveInfo> {
    let strings = manifest_strings(&fs::read(dir.join("manifest")).ok()?)?;
    let name = strings.first()?.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    let display = strings.get(1).map(|s| s.trim()).unwrap_or("");
    let is_sarc = is_sarc_name(&name);
    let header = read_header(dir, strings.len().saturating_sub(2));
    let mission = header.mission.filter(|mission| !mission.trim().is_empty());

    // Player and profile settings are storage entries, not playable saves. LARP also
    // reports no progress for them, the same way the reference launcher filters them.
    if !is_sarc
        && (name == "Player"
            || name.starts_with("Settings")
            || mission.is_none()
            || header.percent.unwrap_or(0) == 0)
    {
        return None;
    }

    let autosave = mission
        .as_deref()
        .is_some_and(|mission| mission.to_ascii_lowercase().contains("autosave"));
    let title = mission
        .as_deref()
        .map(clean_title)
        .filter(|title| !title.is_empty())
        .or_else(|| {
            (!display.is_empty() && !is_sarc_name(display)).then(|| display.to_owned())
        })
        .unwrap_or_else(|| name.clone());

    let thumb = mission
        .as_deref()
        .map(|mission| clean_title(mission))
        .and_then(|mission| thumbs.path_for(&mission));

    let mut size = 0;
    let mut modified = fs::metadata(dir.join("manifest"))
        .and_then(|metadata| metadata.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    for index in 0..strings.len().saturating_sub(2) {
        let path = dir.join(index.to_string());
        if let Ok(metadata) = fs::metadata(&path) {
            size += metadata.len();
            if let Ok(time) = metadata.modified() {
                modified = modified.max(time);
            }
        }
    }

    Some(SaveInfo {
        name,
        title,
        autosave,
        percent: header.percent,
        version,
        thumb,
        modified,
        size,
    })
}

fn is_sarc_name(name: &str) -> bool {
    let Some(digits) = name.strip_prefix("SARC") else {
        return false;
    };
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

fn clean_title(raw: &str) -> String {
    let mut title = raw.replace("(Autosave)", "").replace("(autosave)", "");
    if let Some(open) = title.find("(Autosave") {
        title.truncate(open);
    }
    title = title
        .trim_matches(|c: char| c.is_whitespace() || c == '-' || c == ':' || c == '|')
        .trim()
        .to_owned();
    if title.is_empty() {
        "Autosave".to_owned()
    } else {
        title
    }
}

fn manifest_strings(bytes: &[u8]) -> Option<Vec<String>> {
    let mut at = 0usize;
    let mut strings = Vec::new();
    while at + 4 <= bytes.len() {
        let len = u32::from_le_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        at += 4;
        if at + len > bytes.len() {
            return None;
        }
        strings.push(String::from_utf8_lossy(&bytes[at..at + len]).into_owned());
        at += len;
    }
    (!strings.is_empty()).then_some(strings)
}

#[derive(Default)]
struct Header {
    mission: Option<String>,
    percent: Option<u8>,
}

fn read_header(dir: &Path, data_files: usize) -> Header {
    let mut files: Vec<PathBuf> = (0..data_files)
        .map(|index| dir.join(index.to_string()))
        .filter(|path| path.is_file())
        .collect();
    files.sort_by_key(|path| fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(u64::MAX));

    let mut header = Header::default();
    for path in files {
        let mut buf = [0u8; 512];
        let got = fs::File::open(&path)
            .and_then(|mut file| file.read(&mut buf))
            .unwrap_or(0);
        if got >= 40 && buf[0] == 6 && buf[1] == 0 && buf[2] == 0 && buf[3] == 0 {
            let word = u16::from_le_bytes([buf[26], buf[27]]);
            let mut percent = (word as f32 / 65535.0 * 100.0 + 0.5) as u8;
            if buf[27] == 0xFF || percent > 100 {
                percent = 100;
            }
            let mission = decode_utf16le_z(&buf, 36, got);
            if !mission.is_empty() {
                header.mission = Some(mission);
                header.percent = Some(percent);
                break;
            }
        } else if got >= 0x160 && &buf[..4] == b"ASAV" {
            let mission = decode_utf16le_z(&buf, 0x28, got);
            let raw = f32::from_le_bytes(buf[0x158..0x15C].try_into().unwrap_or([0; 4]));
            if !mission.is_empty() {
                header.mission = Some(mission);
            }
            if raw.is_finite() && (0.0..=100.0).contains(&raw) {
                header.percent = Some(raw.round() as u8);
            }
        }
    }
    header
}

fn decode_utf16le_z(bytes: &[u8], offset: usize, length: usize) -> String {
    let mut text = String::new();
    let mut at = offset;
    while at + 1 < length {
        let ch = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        at += 2;
        if ch == 0 {
            break;
        }
        if (0x20..0x7F).contains(&ch) {
            text.push(char::from_u32(ch as u32).unwrap_or(' '));
        }
    }
    text.trim().to_owned()
}

struct ThumbIndex {
    by_key: BTreeMap<String, PathBuf>,
}

impl ThumbIndex {
    fn new(root: &Path) -> Self {
        let mut by_key = BTreeMap::new();
        for entry in fs::read_dir(root).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path.is_file()
                || !path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
            {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            by_key.entry(normalize(stem)).or_insert(path);
        }
        Self { by_key }
    }

    fn path_for(&self, mission: &str) -> Option<PathBuf> {
        let key = normalize(mission);
        if key.is_empty() {
            return None;
        }
        if let Some(path) = self.by_key.get(&key) {
            return Some(path.clone());
        }
        let alias = match key.as_str() {
            "moses" => "chapter3-moses",
            "chapter1" => "pipework",
            "chapter2" => "chapter2-progress",
            "chapter3" => "chapter3-start",
            "stealthezorruso" => "clonin-keys",
            _ => return None,
        };
        self.by_key.get(alias).cloned()
    }
}

fn normalize(value: &str) -> String {
    // Keep letters and digits only so "Lab Fees" matches "lab-fees.jpg".

    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1_024 {
        format!("{bytes} B")
    } else if bytes < 1_024 * 1_024 {
        format!("{:.0} KB", bytes as f64 / 1_024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1_024.0 * 1_024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::{clean_title, format_size, is_sarc_name, manifest_strings, normalize};

    #[test]
    fn reads_length_prefixed_manifest() {
        let mut bytes = Vec::new();
        for value in ["SARC0015", "SARC0015", "Save Game Data", "Save Game Header"] {
            bytes.extend((value.len() as u32).to_le_bytes());
            bytes.extend(value.as_bytes());
        }
        let strings = manifest_strings(&bytes).expect("manifest");
        assert_eq!(strings[0], "SARC0015");
        assert_eq!(strings[2], "Save Game Data");
    }

    #[test]
    fn strips_autosave_from_title() {
        assert_eq!(clean_title("(Autosave) Coming Home"), "Coming Home");
        assert_eq!(clean_title("Coming Home (Autosave)"), "Coming Home");
    }

    #[test]
    fn matches_thumbnails_without_punctuation() {
        assert_eq!(normalize("Lab Fees"), normalize("lab-fees"));
        assert_eq!(normalize("Photo/Shoot"), normalize("photo-shoot"));
        assert_eq!(normalize("Child's Play"), normalize("childs-play"));
    }

    #[test]
    fn recognises_slots_and_sizes() {
        assert!(is_sarc_name("SARC0001"));
        assert!(!is_sarc_name("Player"));
        assert_eq!(format_size(1_024), "1 KB");
    }

    #[test]
    fn scans_latest_version_and_finds_autosave_thumb() {
        use super::scan;
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("xeis-saves-test-{stamp}"));
        let saves_dir = root.join("saves");
        let thumbs_dir = root.join("thumbs");
        let save_dir = saves_dir
            .join("profile")
            .join("user")
            .join("SARC0002~hash");
        fs::create_dir_all(save_dir.join("v1")).unwrap();
        fs::create_dir_all(save_dir.join("v2")).unwrap();
        fs::create_dir_all(&thumbs_dir).unwrap();

        let mut manifest = Vec::new();
        for value in ["SARC0002", "SARC0002", "Save Game Data", "Save Game Header"] {
            manifest.extend((value.len() as u32).to_le_bytes());
            manifest.extend(value.as_bytes());
        }
        fs::write(save_dir.join("v1/manifest"), &manifest).unwrap();
        fs::write(save_dir.join("v2/manifest"), &manifest).unwrap();
        fs::write(save_dir.join("v2/0"), b"data").unwrap();

        let mut header = vec![0u8; 296];
        header[0] = 6;
        let percent = (8.0_f32 / 100.0 * 65_535.0) as u16;
        header[26..28].copy_from_slice(&percent.to_le_bytes());
        for (index, value) in "(Autosave) Coming Home".encode_utf16().enumerate() {
            let at = 36 + index * 2;
            header[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        fs::write(save_dir.join("v2/1"), header).unwrap();
        fs::write(thumbs_dir.join("coming-home.jpg"), b"image").unwrap();

        let (saves, error) = scan(&saves_dir, &thumbs_dir);
        assert!(error.is_none());
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].version, 2);
        assert!(saves[0].autosave);
        assert_eq!(saves[0].title, "Coming Home");
        assert_eq!(saves[0].percent, Some(8));
        assert!(saves[0]
            .thumb
            .as_ref()
            .is_some_and(|path| path.ends_with("coming-home.jpg")));

        let _ = fs::remove_dir_all(root);
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSave {
    pub slot: String,
    pub title: String,
    pub autosave: bool,
    pub percent: Option<u8>,
    pub version: u32,
    pub modified_ms: u64,
    pub size: u64,
    pub thumb_data_url: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSavesPayload {
    pub saves_dir: PathBuf,
    pub saves: Vec<UserSave>,
    pub error: Option<String>,
}

pub fn scan_user_saves(saves_root: &Path, thumbs_root: &Path) -> UserSavesPayload {
    let (items, error) = scan(saves_root, thumbs_root);
    let saves = items
        .into_iter()
        .map(|s| {
            let modified_ms = s
                .modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let thumb_data_url = s.thumb.as_deref().and_then(read_thumb_data_url);
            UserSave {
                slot: s.name,
                title: s.title,
                autosave: s.autosave,
                percent: s.percent,
                version: s.version,
                modified_ms,
                size: s.size,
                thumb_data_url,
            }
        })
        .collect();
    UserSavesPayload {
        saves_dir: saves_root.to_path_buf(),
        saves,
        error,
    }
}

fn read_thumb_data_url(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())?;
    let mime = match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3f) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3f) as usize] as char } else { '=' });
    }
    out
}
