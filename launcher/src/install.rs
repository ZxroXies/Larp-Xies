use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MFG_REPO: &str = "dashdogy/MFG-Unlocker";
pub const STREAMLINE_REPO: &str = "NVIDIA-RTX/Streamline";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    Mfg,
    Streamline,
}

impl InstallKind {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Mfg => "mfg",
            Self::Streamline => "streamline",
        }
    }

    pub fn repo(self) -> &'static str {
        match self {
            Self::Mfg => MFG_REPO,
            Self::Streamline => STREAMLINE_REPO,
        }
    }
}

pub enum InstallEvent {
    Status(InstallKind, String),
    Progress(InstallKind, u64, u64),
    Done(InstallKind, PathBuf),
    Failed(InstallKind, String),
}

#[derive(Clone)]
struct Asset {
    name: String,
    url: String,
    size: u64,
    digest: Option<String>,
}

pub fn start(kind: InstallKind, target: PathBuf, tx: Sender<InstallEvent>) {
    std::thread::spawn(move || {
        let result = run(kind, &target, &tx);
        match result {
            Ok(path) => {
                let _ = tx.send(InstallEvent::Done(kind, path));
            }
            Err(error) => {
                let _ = tx.send(InstallEvent::Failed(kind, error));
            }
        }
    });
}

fn run(kind: InstallKind, target: &Path, tx: &Sender<InstallEvent>) -> Result<PathBuf, String> {
    let repo = kind.repo();
    let _ = tx.send(InstallEvent::Status(
        kind,
        format!("Looking up the latest release of {repo}..."),
    ));
    let assets = fetch_latest_assets(repo)?;
    let asset = pick_asset(kind, &assets)?;
    let _ = tx.send(InstallEvent::Status(
        kind,
        format!("Downloading {} ({:.0} MB)...", asset.name, asset.size as f64 / 1_048_576.0),
    ));
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let zip_path = std::env::temp_dir().join(format!("xeis-{}-{stamp}.zip", kind.slug()));
    let download = download_to(&asset, &zip_path, kind, tx);
    if let Err(error) = download {
        let _ = fs::remove_file(&zip_path);
        return Err(error);
    }
    let _ = tx.send(InstallEvent::Status(kind, "Extracting...".to_owned()));
    fs::create_dir_all(target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
    let result = match kind {
        InstallKind::Mfg => extract_mfg(&zip_path, target),
        InstallKind::Streamline => extract_streamline(&zip_path, target),
    };
    let _ = fs::remove_file(&zip_path);
    result
}

fn fetch_latest_assets(repo: &str) -> Result<Vec<Asset>, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let response = ureq::get(&url)
        .set("User-Agent", "XeisPortLauncher/0.1")
        .set("Accept", "application/vnd.github+json")
        .call();
    let response = match response {
        Ok(response) => response,
        Err(ureq::Error::Status(404, _)) => {
            return Err(format!("{repo} has no published release"));
        }
        Err(error) => return Err(format!("GitHub request failed: {error}")),
    };
    let value: Value = response
        .into_json()
        .map_err(|e| format!("could not read GitHub response: {e}"))?;
    let mut assets = Vec::new();
    for asset in value
        .get("assets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = asset
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let url = asset
            .get("browser_download_url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if name.is_empty() || url.is_empty() {
            continue;
        }
        assets.push(Asset {
            name,
            url,
            size: asset.get("size").and_then(Value::as_u64).unwrap_or(0),
            digest: asset
                .get("digest")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
    Ok(assets)
}

fn pick_asset(kind: InstallKind, assets: &[Asset]) -> Result<Asset, String> {
    let picked = assets.iter().find(|asset| {
        let name = asset.name.to_ascii_lowercase();
        if !name.ends_with(".zip") {
            return false;
        }
        match kind {
            InstallKind::Mfg => name.contains("mfg"),
            InstallKind::Streamline => {
                !name.contains("aarch64") && !name.contains("arm64") && !name.contains("arm")
            }
        }
    });
    picked
        .cloned()
        .ok_or_else(|| format!("no suitable ZIP asset in the latest {} release", kind.repo()))
}

fn download_to(
    asset: &Asset,
    path: &Path,
    kind: InstallKind,
    tx: &Sender<InstallEvent>,
) -> Result<(), String> {
    let response = ureq::get(&asset.url)
        .set("User-Agent", "XeisPortLauncher/0.1")
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(asset.size);
    let mut reader = response.into_reader();
    let mut file = File::create(path).map_err(|e| format!("cannot write download: {e}"))?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut last_report = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(read) => read,
            Err(error) => {
                let _ = fs::remove_file(path);
                return Err(format!("download failed: {error}"));
            }
        };
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .map_err(|e| format!("cannot write download: {e}"))?;
        hasher.update(&buffer[..read]);
        done += read as u64;
        if done - last_report >= 1024 * 1024 || done == total {
            let _ = tx.send(InstallEvent::Progress(kind, done, total));
            last_report = done;
        }
    }
    file.flush()
        .map_err(|e| format!("cannot finish download: {e}"))?;
    let _ = tx.send(InstallEvent::Progress(kind, done, total));
    if let Some(digest) = &asset.digest {
        if let Some(expected) = digest.strip_prefix("sha256:") {
            let actual = format!("{:x}", hasher.finalize());
            if !actual.eq_ignore_ascii_case(expected) {
                let _ = fs::remove_file(path);
                return Err("download checksum did not match".to_owned());
            }
        }
    }
    Ok(())
}

fn extract_mfg(zip_path: &Path, target: &Path) -> Result<PathBuf, String> {
    let file = File::open(zip_path).map_err(|e| format!("cannot open ZIP: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("bad ZIP: {e}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("bad ZIP entry: {e}"))?;
        if !entry.is_file() {
            continue;
        }
        let name = Path::new(entry.name())
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !name.eq_ignore_ascii_case("MFGUnlocker.dll") {
            continue;
        }
        let destination = target.join("MFGUnlocker.dll");
        let temporary = target.join("MFGUnlocker.dll.tmp");
        let mut output =
            File::create(&temporary).map_err(|e| format!("cannot write MFGUnlocker.dll: {e}"))?;
        std::io::copy(&mut entry, &mut output)
            .map_err(|e| format!("cannot extract MFGUnlocker.dll: {e}"))?;
        output
            .flush()
            .map_err(|e| format!("cannot finish MFGUnlocker.dll: {e}"))?;
        fs::rename(&temporary, &destination)
            .map_err(|e| format!("cannot install MFGUnlocker.dll: {e}"))?;
        return Ok(destination);
    }
    Err("the ZIP does not contain MFGUnlocker.dll".to_owned())
}

fn extract_streamline(zip_path: &Path, target: &Path) -> Result<PathBuf, String> {
    let file = File::open(zip_path).map_err(|e| format!("cannot open ZIP: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("bad ZIP: {e}"))?;
    let mut written = 0usize;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("bad ZIP entry: {e}"))?;
        if !entry.is_file() {
            continue;
        }
        let raw = entry.name().replace('\\', "/");
        let lower = raw.to_ascii_lowercase();
        let in_x64 = lower.contains("bin/x64/");
        let under_bin = lower.contains("bin/");
        let Some(file_name) = Path::new(&raw).file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let lower_name = file_name.to_ascii_lowercase();
        let required_name = lower_name.starts_with("sl.") || lower_name.starts_with("nvngx_");
        // Keep x64 files, plus required DLLs that sit at the archive root. Do not
        // flatten files from other architecture folders over the x64 set.
        if !in_x64 && !(required_name && !under_bin) {
            continue;
        }
        if !(lower_name.ends_with(".dll") || lower_name.ends_with(".json")) {
            continue;
        }
        let destination = target.join(file_name);
        let mut output =
            File::create(&destination).map_err(|e| format!("cannot write {file_name}: {e}"))?;
        std::io::copy(&mut entry, &mut output)
            .map_err(|e| format!("cannot extract {file_name}: {e}"))?;
        written += 1;
    }
    if written == 0 {
        return Err("the ZIP has no Streamline bin/x64 files".to_owned());
    }
    if !target.join("sl.interposer.dll").is_file() {
        return Err("the ZIP did not contain sl.interposer.dll".to_owned());
    }
    Ok(target.to_path_buf())
}
