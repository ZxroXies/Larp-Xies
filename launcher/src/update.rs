use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;

#[derive(Clone)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>,
}

#[derive(Clone)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub assets: Vec<Asset>,
}

pub enum UpdateEvent {
    Checked(Result<Option<Release>, String>),
    Progress(u64, u64),
    Downloaded(Result<PathBuf, String>),
}

pub fn check_async(repo: String, tx: Sender<UpdateEvent>) {
    std::thread::spawn(move || {
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let result = (|| -> Result<Option<Release>, String> {
            let response = ureq::get(&url)
                .set("User-Agent", "XeisPortLauncher/0.1")
                .set("Accept", "application/vnd.github+json")
                .call();
            match response {
                Ok(response) => {
                    let value: Value = response.into_json().map_err(|e| e.to_string())?;
                    let tag = value
                        .get("tag_name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if tag.is_empty() {
                        return Ok(None);
                    }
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
                    Ok(Some(Release {
                        tag,
                        name: value
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        body: value
                            .get("body")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        html_url: value
                            .get("html_url")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        assets,
                    }))
                }
                Err(ureq::Error::Status(404, _)) => Ok(None),
                Err(error) => Err(error.to_string()),
            }
        })();
        let _ = tx.send(UpdateEvent::Checked(result));
    });
}

pub fn download_async(release: Release, asset: Asset, root: PathBuf, tx: Sender<UpdateEvent>) {
    std::thread::spawn(move || {
        let result = (|| -> Result<PathBuf, String> {
            let folder = root.join(safe_name(&release.tag));
            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let file_path = folder.join(safe_name(&asset.name));
            let response = ureq::get(&asset.url)
                .set("User-Agent", "XeisPortLauncher/0.1")
                .call()
                .map_err(|e| e.to_string())?;
            let total = response
                .header("Content-Length")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(asset.size);
            let mut reader = response.into_reader();
            let mut file = File::create(&file_path).map_err(|e| e.to_string())?;
            let mut hasher = Sha256::new();
            let mut done = 0u64;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
                if read == 0 {
                    break;
                }
                file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
                hasher.update(&buffer[..read]);
                done += read as u64;
                let _ = tx.send(UpdateEvent::Progress(done, total));
            }
            file.flush().map_err(|e| e.to_string())?;
            if let Some(digest) = &asset.digest {
                if let Some(expected) = digest.strip_prefix("sha256:") {
                    let actual = format!("{:x}", hasher.finalize());
                    if !actual.eq_ignore_ascii_case(expected) {
                        let _ = fs::remove_file(&file_path);
                        return Err("download checksum did not match".to_owned());
                    }
                }
            }
            if file_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            {
                let out = folder.join("extracted");
                fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                let file = File::open(&file_path).map_err(|e| e.to_string())?;
                let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
                for index in 0..archive.len() {
                    let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
                    let Some(relative) = entry.enclosed_name() else {
                        continue;
                    };
                    let destination = out.join(relative);
                    if entry.is_dir() {
                        fs::create_dir_all(&destination).map_err(|e| e.to_string())?;
                    } else {
                        if let Some(parent) = destination.parent() {
                            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                        }
                        let mut target = File::create(&destination).map_err(|e| e.to_string())?;
                        std::io::copy(&mut entry, &mut target).map_err(|e| e.to_string())?;
                    }
                }
                Ok(out)
            } else {
                Ok(file_path)
            }
        })();
        let _ = tx.send(UpdateEvent::Downloaded(result));
    });
}

fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect()
}

pub fn open_folder(path: &Path) {
    let _ = Command::new("explorer").arg(path).spawn();
}

pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}
