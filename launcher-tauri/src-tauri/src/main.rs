#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bindings;
mod config;
mod hardware;
mod pcsetup;
mod process;
mod runtimes;
mod saves;
mod settings;
mod updater;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use config::{Config, LaunchOptions, validate_path};
use serde::Serialize;
use settings::Values;
use tauri::{AppHandle, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<()>>,
    runner: process::Runner,
}

type Reply<T> = std::result::Result<T, String>;

fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        definitions: settings::definitions(),
        notice,
    }
}

#[tauri::command]
fn hardware_info() -> hardware::Hardware {
    hardware::detect()
}

#[tauri::command]
fn check_path(key: String, path: PathBuf) -> Reply<()> {
    reply(validate_path(&key, &path))
}

#[tauri::command]
fn save_config(state: State<'_, Launcher>, config: Config) -> Reply<()> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        config.save(&state.base)?;
        if !config.paths.game_dir.as_os_str().is_empty()
            && config.paths.game_dir.join("game_scarlett_master.exe").is_file()
        {
            let _ = fs::write(
                state.base.join("game-dir.txt"),
                format!("{}\n", config.paths.game_dir.display()),
            );
        }
        Ok(())
    })())
}

#[tauri::command]
fn load_settings(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::load(&dir)))
}

#[tauri::command]
fn save_settings(state: State<'_, Launcher>, data_dir: PathBuf, changes: Values) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::save(&dir, &changes)))
}

#[tauri::command]
fn load_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::load(&target))
}

#[tauri::command]
fn save_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
    bindings: bindings::Bindings,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings))
}

#[tauri::command]
fn reset_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings::Bindings::default()))
}

#[tauri::command]
fn start_process(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    kind: process::Kind,
    changes: Values,
) -> Reply<()> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Runtime installation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    reply(state.runner.start(app, &state.base, config, kind, changes))
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

#[tauri::command]
async fn runtime_status(larp_exe: PathBuf) -> Reply<Vec<runtimes::Status>> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&larp_exe).ok();
        runtimes::list(root.as_deref())
    })
    .await
    .map_err(|error| error.to_string())
}

fn runtime_operation(
    state: &Launcher,
    exe: &Path,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<runtimes::Status>> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("An installation is already in progress"))?;
    ensure!(
        !state.runner.busy(),
        "Stop the current LARP operation before installing runtimes"
    );
    let root = process::runtime_dir(exe)?;
    action(&root)?;
    Ok(runtimes::list(Some(&root)))
}

#[tauri::command]
async fn install_runtimes(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: Option<String>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::install(&app, root, id.as_deref())
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_runtime(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: String,
    files: Vec<PathBuf>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::import(&app, root, &id, &files)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn check_update() -> Reply<updater::UpdateInfo> {
    async_runtime::spawn_blocking(|| reply(updater::check()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
) -> Reply<updater::UpdateInfo> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another installation or update is already in progress"))?;
            ensure!(
                !state.runner.busy(),
                "Stop XeisPort before installing an update"
            );
            updater::install_and_restart(&app, &state.base, &larp_exe)
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Community links the launcher may open. Only these fixed URLs are accepted.
const COMMUNITY_LINKS: &[(&str, &str)] = &[
    ("fluxer", "https://fluxer.gg/KWtkSeP9"),
    ("kofi", "https://ko-fi.com/skuza"),
    ("larpcity-releases", "https://github.com/larpcity/larp/releases"),
    ("nvidia-driver", "https://www.nvidia.com/en-us/geforce/drivers/"),
];

/// The folder `larp.exe` runs from (its runtimes, the MFG ini), or the
/// launcher's own folder when larp.exe is not chosen yet.
fn runtime_root(state: &Launcher, config: &Config) -> PathBuf {
    process::runtime_dir(&config.paths.larp_exe).unwrap_or_else(|_| state.base.clone())
}

#[tauri::command]
async fn pc_checks(state: State<'_, Launcher>, config: Config, console: String, texture: String) -> Reply<Vec<pcsetup::Check>> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || pcsetup::run_checks(&config, &root, &console, &texture))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pc_fix(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let root = runtime_root(&state, &config);
    let result = async_runtime::spawn_blocking(move || pcsetup::apply(&id, &config, &root))
        .await
        .map_err(|error| error.to_string())?;
    reply(result)
}

#[tauri::command]
fn find_saves(data_dir: PathBuf, extra: Option<PathBuf>) -> Vec<pcsetup::SaveSource> {
    pcsetup::find_saves(&data_dir, extra.as_deref())
}

#[tauri::command]
fn import_saves(state: State<'_, Launcher>, source: PathBuf, data_dir: PathBuf) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(pcsetup::import_saves(&source, &data_dir))
}

#[tauri::command]
fn open_link(name: String) -> Reply<()> {
    reply((|| {
        let url = COMMUNITY_LINKS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, url)| *url)
            .context("Unknown link")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the link in your browser")?;
        Ok(())
    })())
}

#[tauri::command]
fn list_user_saves(data_dir: PathBuf, larp_exe: PathBuf) -> Reply<saves::UserSavesPayload> {
    reply((|| {
        let root = config::data_dir(&data_dir)?;
        let saves_dir = root.join("7952987A").join("saves");
        let exe_dir = larp_exe.parent();
        let pkg_dir = exe_dir.and_then(|d| {
            if d.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
                d.parent()
            } else {
                Some(d)
            }
        });
        let cur_exe = std::env::current_exe().ok();
        let beside = cur_exe.as_deref().and_then(Path::parent);
        let thumbs_dir = [pkg_dir, exe_dir, beside]
            .into_iter()
            .flatten()
            .map(|d| d.join("thumbs"))
            .find(|d| d.is_dir())
            .unwrap_or_else(|| PathBuf::from("thumbs"));
        Ok(saves::scan_user_saves(&saves_dir, &thumbs_dir))
    })())
}

#[tauri::command]
fn open_saves_dir(data_dir: PathBuf) -> Reply<()> {
    reply((|| {
        let root = config::data_dir(&data_dir)?;
        let saves_dir = root.join("7952987A").join("saves");
        fs::create_dir_all(&saves_dir).ok();
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(saves_dir)
            .spawn()
            .context("Opening the saves folder")?;
        Ok(())
    })())
}

#[tauri::command]
fn set_nv_heap(mode: String, larp_exe: PathBuf) -> Reply<String> {
    reply((|| {
        ensure!(larp_exe.is_file(), "larp.exe not found");
        let root = larp_exe.parent().unwrap_or_else(|| Path::new("."));
        let args = match mode.as_str() {
            "1024" => "'nv-profile','--mb','1024'",
            "2048" => "'nv-profile','--mb','2048'",
            "remove" => "'nv-profile','--remove'",
            other => anyhow::bail!("Unknown nv-profile mode: {other}"),
        };
        let escaped_exe = larp_exe.to_string_lossy().replace('\'', "''");
        let escaped_root = root.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$p = Start-Process -FilePath '{escaped_exe}' -ArgumentList {args} -WorkingDirectory '{escaped_root}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode"
        );
        let status = process::command("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .status()
            .context("Running elevated larp.exe nv-profile")?;
        ensure!(status.success(), "Administrator approval canceled or failed.");
        Ok(match mode.as_str() {
            "1024" => "NVIDIA shader heap set to 1024 MB.".into(),
            "2048" => "NVIDIA shader heap set to 2048 MB.".into(),
            _ => "NVIDIA shader heap profile removed.".into(),
        })
    })())
}

#[tauri::command]
fn bundle_logs_zip(
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    data_dir: PathBuf,
    cache_dir: PathBuf,
) -> Reply<String> {
    reply((|| {
        ensure!(larp_exe.is_file(), "larp.exe not found");
        let root = larp_exe.parent().unwrap_or_else(|| Path::new("."));
        let mut cmd = process::command(&larp_exe);
        cmd.current_dir(root).arg("zip-logs");
        if !data_dir.as_os_str().is_empty() {
            cmd.env("LARP_DATA_DIR", &data_dir);
        }
        if !cache_dir.as_os_str().is_empty() {
            cmd.env("LARP_CACHE_DIR", &cache_dir);
        }
        let out = cmd.output().context("Running larp.exe zip-logs")?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        ensure!(
            out.status.success(),
            "zip-logs failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        let logs = state.base.join("logs");
        let _ = process::command(explorer).arg(logs).spawn();
        Ok(if text.is_empty() { "Logs ZIP created.".into() } else { text })
    })())
}

#[tauri::command]
fn clear_shader_cache(cache_dir: PathBuf) -> Reply<String> {
    reply((|| {
        let dir = config::writable_dir(&cache_dir)?;
        let mut removed_any = false;
        for sub in ["shaders", "pipelines"] {
            let p = dir.join(sub);
            if p.is_dir() {
                fs::remove_dir_all(&p)
                    .with_context(|| format!("Clearing {}", p.display()))?;
                removed_any = true;
            }
        }
        Ok(if removed_any {
            "Cleared shader and pipeline caches.".into()
        } else {
            "Shader and pipeline caches are already empty.".into()
        })
    })())
}

#[tauri::command]
fn open_logs(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let logs = state.base.join("logs");
        fs::create_dir_all(&logs).context("Creating the logs folder")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(logs)
            .spawn()
            .context("Opening the logs folder")?;
        Ok(())
    })())
}

#[tauri::command]
fn export_settings_ini(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    dest: PathBuf,
    overrides: Option<settings::Values>,
) -> Reply<()> {
    let _io = state.settings_io.lock().unwrap();
    reply((|| -> Result<()> {
        let data = config::data_dir(&data_dir)?;
        let mut current = settings::load(&data)?;
        if let Some(extra) = overrides {
            for (k, v) in extra {
                if v == settings::DEFAULT {
                    current.remove(&k);
                } else {
                    current.insert(k, v);
                }
            }
        }
        let body = settings::export_ini(&current);
        settings::atomic_write(&dest, body.as_bytes())
    })())
}

#[tauri::command]
fn import_settings_ini(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    src: PathBuf,
) -> Reply<settings::Values> {
    let _io = state.settings_io.lock().unwrap();
    reply((|| -> Result<settings::Values> {
        let data = config::data_dir(&data_dir)?;
        let text = fs::read_to_string(&src)
            .with_context(|| format!("Reading {}", src.display()))?;
        settings::import_ini(&data, &text)
    })())
}

#[tauri::command]
fn apply_recommended_settings(
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    game_dir: PathBuf,
    data_dir: PathBuf,
) -> Reply<String> {
    let _io = state.settings_io.lock().unwrap();
    reply((|| -> Result<String> {
        let data = config::data_dir(&data_dir)?;
        let out = std::process::Command::new(&larp_exe)
            .arg("recommend")
            .arg("--apply")
            .env("LARP_GAME_DIR", &game_dir)
            .env("LARP_DATA_DIR", &data)
            .output()
            .with_context(|| format!("Running {} recommend --apply", larp_exe.display()))?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        ensure!(
            out.status.success(),
            "recommend failed: {}",
            if err.is_empty() { text } else { err }
        );
        Ok(if text.is_empty() {
            "Applied recommended settings for this PC.".into()
        } else {
            text
        })
    })())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LogAnalysis {
    samples: usize,
    fg_samples: usize,
    fg_label: String,
    native_avg_fps: f64,
    native_median_fps: f64,
    native_1_pct_low: f64,
    native_max_fps: f64,
    fg_avg_fps: f64,
    fg_max_fps: f64,
    avg_prep_ms: f64,
    peak_vram_mb: u64,
    vram_budget_mb: u64,
    over_50ms: u64,
    over_100ms: u64,
}

fn parse_number_before<'a>(s: &'a str, marker: &str) -> Option<f64> {
    let idx = s.find(marker)?;
    let prefix = s[..idx].trim_end();
    let token = prefix
        .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?;
    token.parse::<f64>().ok()
}

fn parse_number_after<'a>(s: &'a str, marker: &str) -> Option<f64> {
    let idx = s.find(marker)?;
    let rest = s[idx + marker.len()..].trim_start();
    let token = rest
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?;
    token.parse::<f64>().ok()
}

#[tauri::command]
fn analyze_last_log(state: State<'_, Launcher>) -> Result<LogAnalysis, String> {
    let candidates = [
        state.base.join("logs").join("launcher.log"),
        state.base.join("logs").join("play.log"),
    ];
    let log_path = candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "No launcher.log or play.log found in logs/ yet.".to_string())?;
    let text = fs::read_to_string(&log_path).map_err(|e| e.to_string())?;
    let lines: Vec<&str> = text.lines().collect();
    let last_m1 = lines.iter().rposition(|l| l.contains("minute 1:")).unwrap_or(0);
    let start = last_m1.saturating_sub(120);
    let session = &lines[start..];

    let mut host_fps = Vec::new();
    let mut prep_ms = Vec::new();
    let mut fg_fps = Vec::new();
    let mut fg_label = String::from("FG");
    let mut over_50ms: u64 = 0;
    let mut over_100ms: u64 = 0;
    let mut peak_vram_mb: u64 = 0;
    let mut vram_budget_mb: u64 = 0;

    for &l in session {
        if l.contains("larp_gpu::host:") && l.contains("ms/frame") {
            if let Some(fps) = parse_number_before(l, " fps,") {
                host_fps.push(fps);
            }
            if let Some(prep) = parse_number_before(l, " ms preparing") {
                prep_ms.push(prep);
            }
        }
        if l.contains("pictures shown") {
            if l.contains("xefg:") {
                fg_label = "XeSS FG".into();
            } else if l.contains("dlssfg") || l.contains("slfg") {
                fg_label = "DLSS FG".into();
            }
            if let Some(pics) = parse_number_before(l, " pictures shown") {
                fg_fps.push(pics);
            }
            if let Some(o50) = parse_number_before(l, " over 50 ms") {
                over_50ms += o50 as u64;
            }
            if let Some(o100) = parse_number_before(l, " over 100 ms") {
                over_100ms += o100 as u64;
            }
        }
        if l.contains("the card's own in use ") {
            if let Some(used) = parse_number_after(l, "the card's own in use ") {
                peak_vram_mb = peak_vram_mb.max(used as u64);
            }
            if let Some(budget) = parse_number_after(l, "of a budget of ") {
                vram_budget_mb = vram_budget_mb.max(budget as u64);
            }
        }
    }

    if host_fps.is_empty() {
        return Err("No gameplay frame samples found in the last session log.".into());
    }

    let n = host_fps.len();
    let native_avg_fps = host_fps.iter().sum::<f64>() / n as f64;
    let mut sorted = host_fps.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let native_median_fps = sorted[n / 2];
    let native_1_pct_low = sorted[(n / 100).min(n - 1)];
    let native_max_fps = *sorted.last().unwrap_or(&0.0);
    let avg_prep_ms = if prep_ms.is_empty() {
        0.0
    } else {
        prep_ms.iter().sum::<f64>() / prep_ms.len() as f64
    };
    let fg_samples = fg_fps.len();
    let fg_avg_fps = if fg_samples == 0 {
        0.0
    } else {
        fg_fps.iter().sum::<f64>() / fg_samples as f64
    };
    let fg_max_fps = fg_fps.iter().copied().fold(0.0_f64, f64::max);

    Ok(LogAnalysis {
        samples: n,
        fg_samples,
        fg_label,
        native_avg_fps,
        native_median_fps,
        native_1_pct_low,
        native_max_fps,
        fg_avg_fps,
        fg_max_fps,
        avg_prep_ms,
        peak_vram_mb,
        vram_budget_mb,
        over_50ms,
        over_100ms,
    })
}

/// The build's identity (`build.rs`), kept in the executable as
/// `XeisPort-BUILD-ID:<id>;` for scripts/build-release.ps1 to check.
#[used]
static BUILD_ID: &str = concat!("XeisPort-BUILD-ID:", env!("VODKA_BUILD_ID"), ";");

fn main() {
    std::hint::black_box(BUILD_ID);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            updater::cleanup_old_launcher();
            let user_data = Path::new("F:/UserData");
            let portable = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .filter(|dir| {
                    dir.join("launcher-config.json").is_file()
                        || dir.join("bin").join("larp.exe").is_file()
                        || dir.join("larp.exe").is_file()
                        || dir.join("game-dir.txt").is_file()
                        || dir.join("data").is_dir()
                });
            let base = if let Some(dir) = portable {
                dir
            } else if user_data.is_dir() {
                user_data.join("larp-launcher")
            } else {
                app.path().app_config_dir()?
            };
            let webview_data = base.join("webview");
            fs::create_dir_all(&webview_data)?;
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
            });
            let window = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                let _ = window.state::<Launcher>().runner.stop();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            hardware_info,
            check_path,
            save_config,
            load_settings,
            save_settings,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            runtime_status,
            install_runtimes,
            import_runtime,
            check_update,
            install_update,
            open_logs,
            open_link,
            pc_checks,
            pc_fix,
            find_saves,
            import_saves,
            list_user_saves,
            open_saves_dir,
            set_nv_heap,
            bundle_logs_zip,
            clear_shader_cache,
            analyze_last_log,
            export_settings_ini,
            import_settings_ini,
            apply_recommended_settings,
        ])
        .run(tauri::generate_context!())
        .expect("LARP Launcher failed to start");
}
