use crate::config::IniDoc;
use crate::install::{self, InstallEvent, InstallKind};
use crate::paths::Paths;
use crate::playtime;
use crate::saves::{self, SaveInfo};
use crate::theme::{self, Backgrounds};
use crate::update::{self, Release, UpdateEvent};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, Label, Layout, Margin, ProgressBar, Rect,
    RichText, ScrollArea, Stroke, TextEdit, Ui,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const REPO: &str = "ZxroXies/Larp-Xies";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Saves,
    Settings,
    Performance,
    Keys,
    Mfg,
    Updates,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    SeriesS,
    SeriesX,
}

pub struct LauncherApp {
    paths: Paths,
    cfg: IniDoc,
    settings: IniDoc,
    menu: IniDoc,
    options: IniDoc,
    controls: IniDoc,
    tune: IniDoc,
    mfg: Value,
    mfg_ui: IniDoc,
    tab: Tab,
    profile: Profile,
    mfg_on: bool,
    streamline_on: bool,
    intro: bool,
    game: Option<Child>,
    game_status: String,
    status: String,
    bg: Backgrounds,
    capture: Option<String>,
    paths_test: String,
    paths_assets: String,
    paths_data: String,
    update_rx: Option<Receiver<UpdateEvent>>,
    release: Option<Release>,
    checking: bool,
    downloading: bool,
    progress: (u64, u64),
    downloaded: Option<PathBuf>,
    update_status: String,
    selected_asset: usize,
    install_rx: Option<Receiver<InstallEvent>>,
    install_kind: Option<InstallKind>,
    install_status: String,
    install_progress: (u64, u64),
    playtime_seconds: u64,
    session_started: Option<Instant>,
    last_session_seconds: Option<u64>,
    saves: Vec<SaveInfo>,
    saves_error: Option<String>,
    saves_dirty: bool,
    save_thumbs: HashMap<PathBuf, Option<egui::TextureHandle>>,
    save_fallback: Option<egui::TextureHandle>,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let paths = Paths::discover();
        let cfg = IniDoc::load(&paths.config_file);
        let profile = match cfg.get("profile").unwrap_or("s") {
            "x" | "series-x" | "seriesx" => Profile::SeriesX,
            _ => Profile::SeriesS,
        };
        let mfg_on = cfg.get("mfg").map(|v| v != "0").unwrap_or(true);
        let intro = cfg.get("intro").map(|v| v == "1").unwrap_or(false);
        let tune = IniDoc::load(&paths.launcher_ini);
        let streamline_on = tune
            .get("streamline")
            .map(|value| value == "1")
            .unwrap_or(false);
        let playtime_seconds = tune
            .get("playtime_seconds")
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0);
        let last_session_seconds = tune
            .get("last_session_seconds")
            .and_then(|value| value.trim().parse().ok())
            .filter(|seconds: &u64| *seconds > 0);
        let (save_list, saves_error) = if paths.data_dir.as_os_str().is_empty() {
            (Vec::new(), None)
        } else {
            let (saves, error) = saves::scan(&paths.saves_dir(), &paths.thumbs_dir());
            (saves, error)
        };
        let save_fallback = theme::embedded_save_texture(&cc.egui_ctx);
        let mut app = Self {
            settings: IniDoc::default(),
            menu: IniDoc::default(),
            options: IniDoc::default(),
            controls: IniDoc::default(),
            tune: IniDoc::default(),
            mfg: json!({}),
            mfg_ui: IniDoc::default(),
            tab: Tab::Play,
            profile,
            mfg_on,
            streamline_on,
            intro,
            game: None,
            game_status: "Ready".to_owned(),
            status: String::new(),
            bg: Backgrounds::new(&cc.egui_ctx, &paths.assets_dir),
            capture: None,
            paths_test: paths.test_dir.display().to_string(),
            paths_assets: paths.assets_dir.display().to_string(),
            paths_data: paths.data_dir.display().to_string(),
            update_rx: None,
            release: None,
            checking: false,
            downloading: false,
            progress: (0, 0),
            downloaded: None,
            update_status: "Not checked yet.".to_owned(),
            selected_asset: 0,
            install_rx: None,
            install_kind: None,
            install_status: String::new(),
            install_progress: (0, 0),
            playtime_seconds,
            session_started: None,
            last_session_seconds,
            saves: save_list,
            saves_error,
            saves_dirty: false,
            save_thumbs: HashMap::new(),
            save_fallback,
            cfg,
            paths,
        };
        app.load_docs();
        if app.paths.test_dir.as_os_str().is_empty() {
            app.status = "Game package not found. Set the test folder in Settings > Paths.".to_owned();
        }
        match crate::icon::ensure_for_build(&app.paths) {
            Ok(Some(note)) => app.status = note,
            Ok(None) => {}
            Err(error) => app.status = format!("Build icon was not updated: {error}"),
        }
        app.start_update_check();
        app
    }

    fn load_docs(&mut self) {
        self.settings = IniDoc::load(&self.paths.settings());
        self.menu = IniDoc::load(&self.paths.menu_style());
        self.options = IniDoc::load(&self.paths.options());
        self.controls = IniDoc::load(&self.paths.controls());
        self.tune = IniDoc::load(&self.paths.launcher_ini);
        self.streamline_on = self
            .tune
            .get("streamline")
            .map(|value| value == "1")
            .unwrap_or(false);
        self.mfg_ui = IniDoc::load(&self.paths.mfg_ui());
        self.mfg = std::fs::read_to_string(self.paths.mfg_json())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        self.paths_test = self.paths.test_dir.display().to_string();
        self.paths_assets = self.paths.assets_dir.display().to_string();
        self.paths_data = self.paths.data_dir.display().to_string();
    }

    fn save_cfg(&mut self) {
        self.cfg.set(
            "profile",
            match self.profile {
                Profile::SeriesS => "s",
                Profile::SeriesX => "x",
            },
        );
        self.cfg.set("mfg", if self.mfg_on { "1" } else { "0" });
        self.cfg.set("intro", if self.intro { "1" } else { "0" });
        if let Err(error) = self.cfg.save(&self.paths.config_file) {
            self.status = format!("Could not save launcher settings: {error}");
        }
    }

    fn save_all(&mut self) {
        self.save_cfg();
        self.tune
            .set("streamline", if self.streamline_on { "1" } else { "0" });
        let mut errors = Vec::new();
        if !self.paths.data_dir.as_os_str().is_empty() {
            for (doc, path) in [
                (&self.settings, self.paths.settings()),
                (&self.menu, self.paths.menu_style()),
            ] {
                if let Err(error) = doc.save(&path) {
                    errors.push(error.to_string());
                }
            }
        }
        if !self.paths.test_dir.as_os_str().is_empty() {
            for (doc, path) in [
                (&self.options, self.paths.options()),
                (&self.controls, self.paths.controls()),
                (&self.tune, self.paths.launcher_ini.clone()),
                (&self.mfg_ui, self.paths.mfg_ui()),
            ] {
                if let Err(error) = doc.save(&path) {
                    errors.push(error.to_string());
                }
            }
            if let Ok(text) = serde_json::to_string_pretty(&self.mfg) {
                if let Err(error) = std::fs::write(self.paths.mfg_json(), text) {
                    errors.push(error.to_string());
                }
            }
        }
        if errors.is_empty() {
            self.status = "Saved.".to_owned();
        } else {
            self.status = format!("Save problem: {}", errors.join("; "));
        }
    }

    fn save_settings(&mut self) {
        let mut errors = Vec::new();
        if !self.paths.data_dir.as_os_str().is_empty() {
            for (doc, path) in [
                (&self.settings, self.paths.settings()),
                (&self.menu, self.paths.menu_style()),
            ] {
                if let Err(error) = doc.save(&path) {
                    errors.push(error.to_string());
                }
            }
        }
        self.status = if errors.is_empty() {
            "Settings saved.".to_owned()
        } else {
            format!("Save problem: {}", errors.join("; "))
        };
    }

    fn apply_paths(&mut self, ctx: &egui::Context) {
        self.cfg.set("test_dir", self.paths_test.trim());
        self.cfg.set("assets_dir", self.paths_assets.trim());
        self.cfg.set("data_dir", self.paths_data.trim());
        self.save_cfg();
        self.paths = Paths::discover();
        self.load_docs();
        self.bg = Backgrounds::new(ctx, &self.paths.assets_dir);
        self.save_thumbs.clear();
        self.reload_saves();
        self.status = if self.paths.test_dir.as_os_str().is_empty() {
            "Game package not found. Check the test folder path.".to_owned()
        } else {
            "Paths applied.".to_owned()
        };
    }

    fn mfg_ready(&self) -> bool {
        self.paths.mfg_ready()
    }

    fn streamline_path(&self) -> PathBuf {
        self.paths
            .streamline_dir(&self.options.get_or("streamline_dir", "default"))
    }

    fn streamline_ready(&self) -> bool {
        self.streamline_path().join("sl.interposer.dll").is_file()
    }

    fn save_tune(&mut self) {
        self.tune
            .set("streamline", if self.streamline_on { "1" } else { "0" });
        if let Err(error) = self.tune.save(&self.paths.launcher_ini) {
            self.status = format!("Could not save launcher.ini: {error}");
        }
    }

    fn choose_game_folder(&mut self) {
        if self.paths.test_dir.as_os_str().is_empty() {
            self.status = "Set the test package path first in Settings > Paths.".to_owned();
            return;
        }
        let Some(folder) = pick_folder("Select the folder that contains game_scarlett_master.exe") else {
            return;
        };
        let folder = folder.canonicalize().unwrap_or(folder);
        let title = folder.join("game_scarlett_master.exe");
        match self.paths.set_game_dir(&folder) {
            Ok(()) => {
                self.status = if title.is_file() {
                    format!("Game folder set: {}", folder.display())
                } else {
                    format!(
                        "Folder saved, but game_scarlett_master.exe was not found in {}.",
                        folder.display()
                    )
                };
            }
            Err(error) => {
                self.status = format!("Could not save game-dir.txt: {error}");
            }
        }
    }

    fn start_install(&mut self, kind: InstallKind) {
        if self.install_rx.is_some() {
            self.status = "Another component is installing. Wait for it to finish.".to_owned();
            return;
        }
        if self.paths.test_dir.as_os_str().is_empty() {
            self.status = "Set the test package path first in Settings > Paths.".to_owned();
            return;
        }
        let target = match kind {
            InstallKind::Mfg => self
                .paths
                .mfg_dll()
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.paths.test_dir.join("bin/mfg-unlocker")),
            InstallKind::Streamline => self.streamline_path(),
        };
        let (tx, rx) = mpsc::channel();
        install::start(kind, target, tx);
        self.install_kind = Some(kind);
        self.install_status = "Starting download...".to_owned();
        self.install_progress = (0, 0);
        self.install_rx = Some(rx);
        self.status = match kind {
            InstallKind::Mfg => "Installing MFG Unlocker...".to_owned(),
            InstallKind::Streamline => "Installing NVIDIA Streamline...".to_owned(),
        };
    }

    fn poll_install(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.install_rx else {
            return;
        };
        let mut events = Vec::new();
        while let Ok(event) = rx.try_recv() {
            events.push(event);
        }
        for event in events {
            match event {
                InstallEvent::Status(kind, message) => {
                    self.install_kind = Some(kind);
                    self.install_status = message;
                }
                InstallEvent::Progress(kind, done, total) => {
                    self.install_kind = Some(kind);
                    self.install_progress = (done, total);
                }
                InstallEvent::Done(kind, path) => {
                    self.install_rx = None;
                    self.install_kind = None;
                    self.install_status = format!("Installed to {}", path.display());
                    match kind {
                        InstallKind::Mfg => {
                            self.mfg_on = true;
                            self.save_cfg();
                            self.status =
                                "MFG Unlocker installed. Turn Frame generation on in F10."
                                    .to_owned();
                        }
                        InstallKind::Streamline => {
                            self.streamline_on = true;
                            self.save_tune();
                            self.status = "NVIDIA Streamline installed and selected.".to_owned();
                        }
                    }
                }
                InstallEvent::Failed(kind, error) => {
                    self.install_rx = None;
                    self.install_kind = None;
                    self.install_status = format!("Install failed: {error}");
                    self.status = format!("Install failed: {error}");
                    if let InstallKind::Mfg = kind {
                        self.mfg_on = false;
                        self.save_cfg();
                    }
                }
            }
        }
        if self.install_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn start_update_check(&mut self) {
        if self.checking {
            return;
        }
        let (tx, rx) = mpsc::channel();
        update::check_async(REPO.to_owned(), tx);
        self.update_rx = Some(rx);
        self.checking = true;
        self.update_status = "Checking GitHub releases...".to_owned();
    }

    fn download_selected(&mut self) {
        let Some(release) = self.release.clone() else {
            return;
        };
        let Some(asset) = release.assets.get(self.selected_asset).cloned() else {
            self.update_status = "This release has no downloadable file.".to_owned();
            return;
        };
        let (tx, rx) = mpsc::channel();
        update::download_async(
            release,
            asset,
            self.paths.exe_dir.join("updates"),
            tx,
        );
        self.update_rx = Some(rx);
        self.downloading = true;
        self.downloaded = None;
        self.progress = (0, 0);
        self.update_status = "Downloading...".to_owned();
    }

    fn poll_updates(&mut self) {
        let Some(rx) = &self.update_rx else {
            return;
        };
        let mut done = false;
        while let Ok(event) = rx.try_recv() {
            match event {
                UpdateEvent::Checked(Ok(Some(release))) => {
                    let latest = release.tag.trim_start_matches('v').to_owned();
                    self.update_status = if latest == VERSION {
                        format!("Up to date (v{latest}).")
                    } else {
                        format!("Update available: {}", release.tag)
                    };
                    self.selected_asset = release
                        .assets
                        .iter()
                        .position(|asset| asset.name.to_ascii_lowercase().ends_with(".zip"))
                        .unwrap_or(0);
                    self.release = Some(release);
                    self.checking = false;
                    done = true;
                }
                UpdateEvent::Checked(Ok(None)) => {
                    self.update_status = "No releases yet in this repository.".to_owned();
                    self.checking = false;
                    done = true;
                }
                UpdateEvent::Checked(Err(error)) => {
                    self.update_status = format!("Update check failed: {error}");
                    self.checking = false;
                    done = true;
                }
                UpdateEvent::Progress(done_bytes, total) => {
                    self.progress = (done_bytes, total);
                }
                UpdateEvent::Downloaded(Ok(path)) => {
                    self.downloading = false;
                    self.update_status = format!("Downloaded to {}", path.display());
                    self.downloaded = Some(path);
                    done = true;
                }
                UpdateEvent::Downloaded(Err(error)) => {
                    self.downloading = false;
                    self.update_status = format!("Download failed: {error}");
                    done = true;
                }
            }
        }
        if done {
            self.update_rx = None;
        }
    }

    fn handle_capture(&mut self, ctx: &egui::Context) {
        let Some(key) = self.capture.clone() else {
            return;
        };
        let mut found = None;
        ctx.input(|input| {
            for (candidate, name) in KEYMAP {
                if input.key_pressed(*candidate) {
                    found = Some(*name);
                    break;
                }
            }
        });
        if let Some(name) = found {
            self.controls.set(&key, name);
            self.capture = None;
            self.status = format!("Bound {} to {name}. Save keybinds to keep it.", pretty_key(&key));
        }
        ctx.request_repaint_after(Duration::from_millis(33));
    }

    fn poll_game(&mut self, ctx: &egui::Context) {
        let Some(mut child) = self.game.take() else {
            return;
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.finish_session();
                self.saves_dirty = true;
                self.game_status = format!("Game closed ({status})");
                self.status = "The game process ended.".to_owned();
            }
            Ok(None) => {
                self.game_status = "Game running".to_owned();
                self.game = Some(child);
                ctx.request_repaint_after(Duration::from_millis(800));
            }
            Err(error) => {
                self.game_status = "Game state unknown".to_owned();
                self.status = format!("Could not read the game process: {error}");
                self.game = Some(child);
                ctx.request_repaint_after(Duration::from_millis(800));
            }
        }
    }

    fn launch(&mut self, prewarm: bool, ctx: &egui::Context) {
        if !self.paths.game_ready() {
            self.status = "Game folder not set. Choose the folder with game_scarlett_master.exe.".to_owned();
            return;
        }
        if self.install_rx.is_some() {
            self.status = "Wait for the current install to finish.".to_owned();
            return;
        }
        let mfg_ready = self.mfg_ready();
        if self.streamline_on && !self.streamline_ready() {
            self.status = "Streamline is selected but not installed. Install it in the MFG tab.".to_owned();
            return;
        }
        self.save_all();
        let script = self.paths.launch_script();
        if !script.is_file() {
            self.status = format!("Launcher script not found: {}", script.display());
            return;
        }
        if self.game.is_some() {
            return;
        }
        let mut command = Command::new("powershell");
        command.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.display().to_string(),
        ]);
        if self.profile == Profile::SeriesS {
            command.arg("-SeriesS");
        }
        if self.mfg_on && mfg_ready {
            command.arg("-Mfg");
        }
        if self.intro && !prewarm {
            command.arg("-Intro");
        }
        if prewarm {
            command.arg("-Prewarm");
        }
        command
            .current_dir(&self.paths.test_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        match command.spawn() {
            Ok(child) => {
                self.game = Some(child);
                if !prewarm {
                    self.session_started = Some(Instant::now());
                }
                self.game_status = if prewarm {
                    "Prewarming shaders".to_owned()
                } else {
                    "Game running".to_owned()
                };
                self.status = if prewarm {
                    "Prewarm started. It closes when every pipeline is made.".to_owned()
                } else {
                    let with_mfg = self.mfg_on && mfg_ready;
                    let mut message = format!(
                        "Started as Xbox Series {}{}.",
                        if self.profile == Profile::SeriesS { "S" } else { "X" },
                        if with_mfg { " with MFG" } else { "" }
                    );
                    if self.mfg_on && !mfg_ready {
                        message.push_str(" MFG Unlocker is missing, so it started without MFG.");
                    }
                    message
                };
                ctx.request_repaint_after(Duration::from_millis(500));
            }
            Err(error) => {
                self.status = format!("Could not start the game: {error}");
            }
        }
    }

    fn session_elapsed(&self) -> u64 {
        self.session_started
            .map(|started| started.elapsed().as_secs())
            .unwrap_or(0)
    }

    fn finish_session(&mut self) {
        if let Some(started) = self.session_started.take() {
            let seconds = started.elapsed().as_secs();
            if seconds > 0 {
                self.playtime_seconds = self.playtime_seconds.saturating_add(seconds);
                self.last_session_seconds = Some(seconds);
            }
            self.save_playtime();
        }
    }

    fn save_playtime(&mut self) {
        if self.paths.launcher_ini.as_os_str().is_empty() {
            return;
        }
        self.tune
            .set("playtime_seconds", self.playtime_seconds.to_string());
        self.tune.set(
            "last_session_seconds",
            self.last_session_seconds.unwrap_or(0).to_string(),
        );
        if let Err(error) = self.tune.save(&self.paths.launcher_ini) {
            self.status = format!("Could not save playtime: {error}");
        }
    }

    fn reload_saves(&mut self) {
        let (saves, error) = if self.paths.data_dir.as_os_str().is_empty() {
            (Vec::new(), None)
        } else {
            saves::scan(&self.paths.saves_dir(), &self.paths.thumbs_dir())
        };
        self.saves = saves;
        self.saves_error = error;
        self.saves_dirty = false;
        self.save_thumbs.clear();
    }

    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("xeis-header")
            .exact_height(64.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(9, 7, 13, 206))
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.bg.logo {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(
                            logo.id(),
                            egui::vec2(38.0, 38.0),
                        )));
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("XEIS PORT")
                                .size(21.0)
                                .strong()
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new("LAUNCHER")
                                .size(9.0)
                                .color(theme::pink()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("v{VERSION}"))
                                .size(11.0)
                                .color(theme::muted()),
                        );
                        if self.update_available() {
                            ui.label(
                                RichText::new("UPDATE")
                                    .size(10.0)
                                    .strong()
                                    .color(theme::orange()),
                            );
                        } else {
                            ui.label(
                                RichText::new("TEST BUILD")
                                    .size(10.0)
                                    .color(theme::muted()),
                            );
                        }
                    });
                });
            });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("xeis-nav")
            .exact_width(214.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(7, 5, 11, 218))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.add_space(8.0);
                if let Some(logo) = &self.bg.full_logo {
                    egui::Frame::new()
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(Margin::same(4))
                        .show(ui, |ui| {
                            ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                logo.id(),
                                egui::vec2(140.0, 109.0),
                            )));
                        });
                } else if let Some(logo) = &self.bg.logo {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        logo.id(),
                        egui::vec2(58.0, 58.0),
                    )));
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new("SUPPORTED TITLE")
                        .size(12.0)
                        .strong()
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new("Xbox Series S / X")
                        .size(10.0)
                        .color(theme::muted()),
                );
                ui.add_space(12.0);
                ui.label(RichText::new("MY LIBRARY").size(9.0).strong().color(theme::muted()));
                ui.add_space(4.0);
                self.nav_button(ui, Tab::Play, "PLAY");
                self.nav_button(ui, Tab::Saves, "SAVES");
                ui.add_space(8.0);
                ui.label(RichText::new("TUNING").size(9.0).strong().color(theme::muted()));
                ui.add_space(4.0);
                self.nav_button(ui, Tab::Settings, "SETTINGS");
                self.nav_button(ui, Tab::Performance, "PERFORMANCE");
                self.nav_button(ui, Tab::Keys, "KEYBINDS");
                ui.add_space(8.0);
                ui.label(RichText::new("BUILD").size(9.0).strong().color(theme::muted()));
                ui.add_space(4.0);
                self.nav_button(ui, Tab::Mfg, "MFG");
                self.nav_button(ui, Tab::Updates, "UPDATES");
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        RichText::new(&self.game_status)
                            .size(10.0)
                            .color(if self.game.is_some() {
                                theme::orange()
                            } else {
                                theme::muted()
                            }),
                    );
                    ui.label(
                        RichText::new(if self.paths.test_dir.as_os_str().is_empty() {
                            "game package: missing"
                        } else {
                            "game package: found"
                        })
                        .size(10.0)
                        .color(theme::muted()),
                    );
                    ui.label(RichText::new("XEIS PORT // COMPAT LAYER").size(9.0).color(theme::pink()));
                });
            });
    }

    fn nav_button(&mut self, ui: &mut Ui, tab: Tab, label: &str) {
        let active = self.tab == tab;
        let fill = if active {
            theme::pink()
        } else {
            Color32::TRANSPARENT
        };
        let color = if active {
            Color32::from_rgb(15, 9, 16)
        } else {
            theme::text()
        };
        let button = Button::new(RichText::new(label).size(14.0).strong().color(color))
            .fill(fill)
            .stroke(Stroke::NONE);
        if ui.add_sized([ui.available_width(), 34.0], button).clicked() {
            self.tab = tab;
        }
        ui.add_space(1.0);
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("xeis-status")
            .exact_height(30.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(7, 5, 11, 206))
                    .inner_margin(Margin::symmetric(16, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.status.is_empty() {
                            "Ready."
                        } else {
                            &self.status
                        })
                        .size(10.0)
                        .color(theme::muted()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(&self.game_status).size(10.0).color(
                            if self.game.is_some() {
                                theme::orange()
                            } else {
                                theme::muted()
                            },
                        ));
                    });
                });
            });
    }

    fn home(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let game_ready = self.paths.game_ready();
        let mfg_ready = self.mfg_ready();
        let streamline_ready = self.streamline_ready();
        let running = self.game.is_some();
        let live_seconds = self.session_elapsed();
        let total_seconds = self.playtime_seconds.saturating_add(live_seconds);
        let session_seconds = if running {
            live_seconds
        } else {
            self.last_session_seconds.unwrap_or(0)
        };

        if self.paths.test_dir.as_os_str().is_empty() {
            theme::card().show(ui, |ui| {
                ui.label(
                    RichText::new("GAME PACKAGE NOT FOUND")
                        .size(13.0)
                        .strong()
                        .color(theme::orange()),
                );
                ui.label(
                    RichText::new("Set the test folder in Settings > Paths.")
                        .color(theme::muted()),
                );
            });
            ui.add_space(10.0);
        } else if !game_ready {
            let mut pick = false;
            theme::card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("GAME FOLDER NOT SET")
                                .size(13.0)
                                .strong()
                                .color(theme::orange()),
                        );
                        ui.label(
                            RichText::new("Choose the folder that contains game_scarlett_master.exe.")
                                .color(theme::muted()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if folder_button(ui, "Set the game folder").clicked() {
                            pick = true;
                        }
                    });
                });
            });
            if pick {
                self.choose_game_folder();
            }
            ui.add_space(10.0);
        }

        theme::glass().show(ui, |ui| {
            ui.columns(2, |cols| {
                let left = &mut cols[0];
                left.label(
                    RichText::new("WELCOME TO XEIS")
                        .size(11.0)
                        .strong()
                        .color(theme::orange()),
                );
                left.add_space(2.0);
                if let Some(logo) = &self.bg.full_logo {
                    left.add(egui::Image::new(egui::load::SizedTexture::new(
                        logo.id(),
                        egui::vec2(330.0, 255.0),
                    )));
                } else {
                    left.label(
                        RichText::new("XEIS PORT")
                            .size(44.0)
                            .strong()
                            .color(theme::text()),
                    );
                }
                left.label(
                    RichText::new("XBOX SERIES TITLE")
                        .size(23.0)
                        .strong()
                        .color(theme::text()),
                );
                left.label(
                    RichText::new("LARP // XEIS PORT")
                        .size(14.0)
                        .color(theme::pink()),
                );
                left.add_space(6.0);
                left.label(
                    RichText::new(
                        "Your city, your build. Start a session, tune the layer, and pick up where you left off.",
                    )
                    .size(12.0)
                    .color(theme::muted()),
                );
                left.add_space(12.0);
                let play = Button::new(
                    RichText::new(if running { "GAME RUNNING" } else { "PLAY" })
                        .size(24.0)
                        .strong()
                        .color(if running {
                            theme::muted()
                        } else {
                            Color32::from_rgb(18, 8, 16)
                        }),
                )
                .fill(if running {
                    Color32::from_rgba_premultiplied(40, 34, 50, 220)
                } else {
                    theme::pink()
                });
                if left
                    .add_enabled(
                        !running && game_ready,
                        play.min_size(egui::vec2(left.available_width(), 56.0)),
                    )
                    .clicked()
                {
                    self.launch(false, ctx);
                }
                if !game_ready {
                    left.label(
                        RichText::new("Set the game folder to start.")
                            .size(10.0)
                            .color(theme::orange()),
                    );
                }
                left.add_space(4.0);
                left.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !running && game_ready,
                            Button::new("PREWARM SHADERS"),
                        )
                        .clicked()
                    {
                        self.launch(true, ctx);
                    }
                    if ui.button("OPEN LOGS").clicked() {
                        update::open_folder(&logs_dir(&self.paths));
                    }
                });
                left.add_space(6.0);
                left.label(
                    RichText::new(&self.game_status)
                        .size(10.0)
                        .color(if running { theme::orange() } else { theme::muted() }),
                );
                if self.update_available() {
                    left.label(
                        RichText::new("A new release is available.")
                            .size(10.0)
                            .color(theme::orange()),
                    );
                }

                let right = &mut cols[1];
                if self.playtime_card(right, total_seconds, session_seconds, running) {
                    self.tab = Tab::Saves;
                }
                right.add_space(10.0);
                theme::card().show(right, |ui| {
                    ui.label(
                        RichText::new("LAUNCH CONFIGURATION")
                            .size(10.0)
                            .strong()
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    self.profile_combo(ui);
                    ui.add_space(4.0);
                    if ui
                        .add_enabled(
                            mfg_ready,
                            egui::Checkbox::new(
                                &mut self.mfg_on,
                                "MFG Unlocker + DLSS frame generation",
                            ),
                        )
                        .changed()
                    {
                        self.save_cfg();
                    }
                    if !mfg_ready {
                        ui.label(
                            RichText::new("MFG Unlocker is not installed.")
                                .size(10.0)
                                .color(theme::orange()),
                        );
                        if ui.button("SET UP MFG").clicked() {
                            self.tab = Tab::Mfg;
                        }
                    } else {
                        ui.label(
                            RichText::new("Passes -Mfg. Turn Frame generation on in F10.")
                                .size(10.0)
                                .color(theme::muted()),
                        );
                    }
                    ui.horizontal(|ui| {
                        status_dot(ui, streamline_ready);
                        ui.label(
                            RichText::new(if self.streamline_on {
                                if streamline_ready {
                                    "Streamline selected"
                                } else {
                                    "Streamline missing"
                                }
                            } else {
                                "Own pacing (default)"
                            })
                            .size(10.0)
                            .color(if self.streamline_on && !streamline_ready {
                                theme::orange()
                            } else {
                                theme::muted()
                            }),
                        );
                    });
                    if ui.checkbox(&mut self.intro, "Keep intro video").changed() {
                        self.save_cfg();
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.columns(3, |cols| {
            quick_card(&mut cols[0], "PROFILE", match self.profile {
                Profile::SeriesS => "Xbox Series S",
                Profile::SeriesX => "Xbox Series X",
            });
            let game_path = self.paths.game_dir();
            if game_card(&mut cols[1], &game_path, game_ready) {
                self.choose_game_folder();
            }
            let build = if self.paths.build_line().is_empty() {
                "no BUILD.txt".to_owned()
            } else {
                self.paths.build_line()
            };
            quick_card(&mut cols[2], "BUILD", &build);
        });

        ui.add_space(10.0);
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("SHORTCUTS")
                        .size(9.0)
                        .strong()
                        .color(theme::muted()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} saves{} · {}",
                            self.saves.len(),
                            if self.saves.iter().any(|save| save.autosave) {
                                " (autosave ready)"
                            } else {
                                ""
                            },
                            saves::format_size(self.saves.iter().map(|save| save.size).sum())
                        ))
                        .size(10.0)
                        .color(theme::muted()),
                    );
                });
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("SAVES").clicked() {
                    self.tab = Tab::Saves;
                }
                if ui.button("SAVES FOLDER").clicked() {
                    update::open_folder(&self.paths.saves_dir());
                }
                if ui.button("GAME FOLDER").clicked() {
                    update::open_folder(Path::new(&self.paths.game_dir()));
                }
                if ui.button("PACKAGE FOLDER").clicked() {
                    update::open_folder(&self.paths.test_dir);
                }
            });
        });
    }

    fn playtime_card(
        &self,
        ui: &mut Ui,
        total_seconds: u64,
        session_seconds: u64,
        running: bool,
    ) -> bool {
        let mut view_saves = false;
        theme::card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("PLAY TIME")
                    .size(10.0)
                    .strong()
                    .color(theme::pink()),
            );
                        if total_seconds == 0 && session_seconds == 0 && !running {
                ui.label(
                    RichText::new("Not played yet").size(22.0).strong().color(theme::text()),
                );
                ui.label(
                    RichText::new("Sessions started here are counted automatically.")
                        .size(10.0)
                        .color(theme::muted()),
                );
            } else {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ALL TIME").size(8.0).strong().color(theme::muted()));
                        ui.label(
                            RichText::new(playtime::format(total_seconds))
                                .size(25.0)
                                .strong()
                                .color(theme::text()),
                        );
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if running { "THIS SESSION" } else { "LAST SESSION" })
                                .size(8.0)
                                .strong()
                                .color(theme::muted()),
                        );
                        let session = if running || self.last_session_seconds.is_some() {
                            playtime::format(session_seconds)
                        } else {
                            "—".to_owned()
                        };
                        ui.label(
                            RichText::new(session)
                                .size(17.0)
                                .strong()
                                .color(if running { theme::orange() } else { theme::text() }),
                        );
                    });
                });
                ui.label(
                    RichText::new("All time counts every session started from this launcher.")
                        .size(9.0)
                        .color(theme::muted()),
                );
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} save{}",
                        self.saves.len(),
                        if self.saves.len() == 1 { "" } else { "s" }
                    ))
                    .size(11.0)
                    .color(theme::text()),
                );
                if self.saves.iter().any(|save| save.autosave) {
                    badge(ui, "AUTOSAVE", theme::orange());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("VIEW SAVES").clicked() {
                        view_saves = true;
                    }
                });
            });
        });
        view_saves
    }

    fn saves_tab(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if self.saves_dirty {
            self.reload_saves();
        }

        let mut refresh = false;
        let mut open_folder = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("SAVES")
                        .size(38.0)
                        .strong()
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new("Your story saves and the game's own autosave, with mission art.")
                        .size(12.0)
                        .color(theme::muted()),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("OPEN FOLDER").clicked() {
                    open_folder = true;
                }
                if ui.button("REFRESH").clicked() {
                    refresh = true;
                }
            });
        });
        if refresh {
            self.reload_saves();
        }
        if open_folder {
            update::open_folder(&self.paths.saves_dir());
        }

        ui.add_space(10.0);
        let saves = self.saves.clone();
        let autosave = saves.iter().find(|save| save.autosave).cloned();
        let user_saves: Vec<SaveInfo> = saves.iter().filter(|save| !save.autosave).cloned().collect();
        let total_size: u64 = saves.iter().map(|save| save.size).sum();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} save{} · {}",
                    saves.len(),
                    if saves.len() == 1 { "" } else { "s" },
                    saves::format_size(total_size)
                ))
                .size(11.0)
                .strong()
                .color(theme::muted()),
            );
            if autosave.is_some() {
                badge(ui, "AUTOSAVE FOUND", theme::orange());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("Newest save first")
                        .size(10.0)
                        .color(theme::muted()),
                );
            });
        });

        if let Some(error) = &self.saves_error {
            ui.add_space(8.0);
            theme::card().show(ui, |ui| {
                ui.label(RichText::new(error).size(11.0).color(theme::orange()));
            });
        }

        if saves.is_empty() {
            ui.add_space(10.0);
            theme::glass().show(ui, |ui| {
                ui.add_space(8.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("NO SAVES YET")
                            .size(16.0)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new("Start the game and make a save, or let the autosave write one.")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(self.paths.saves_dir().display().to_string())
                            .size(9.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(8.0);
                });
            });
            return;
        }

        let mut thumbs = std::mem::take(&mut self.save_thumbs);

        if let Some(auto) = &autosave {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("AUTOSAVE")
                        .size(10.0)
                        .strong()
                        .color(theme::orange()),
                );
                ui.label(
                    RichText::new("The game updates this one itself.")
                        .size(10.0)
                        .color(theme::muted()),
                );
            });
            save_card(ui, ctx, auto, &mut thumbs, &self.save_fallback, true);
            ui.add_space(14.0);
        }

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("YOUR SAVES")
                    .size(10.0)
                    .strong()
                    .color(theme::pink()),
            );
            ui.label(
                RichText::new(format!(
                    "{} manual save{}",
                    user_saves.len(),
                    if user_saves.len() == 1 { "" } else { "s" }
                ))
                .size(10.0)
                .color(theme::muted()),
            );
        });
        ui.add_space(2.0);
        if user_saves.is_empty() {
            theme::card().show(ui, |ui| {
                ui.label(
                    RichText::new("No manual saves yet. The autosave above is the latest state.")
                        .size(11.0)
                        .color(theme::muted()),
                );
            });
        } else {
            let columns = if ui.available_width() >= 820.0 { 3 } else { 2 };
            let mut rows = user_saves.chunks(columns);
            while let Some(row) = rows.next() {
                ui.columns(columns, |cols| {
                    for (index, save) in row.iter().enumerate() {
                        save_card(&mut cols[index], ctx, save, &mut thumbs, &self.save_fallback, false);
                    }
                });
                if rows.len() > 0 {
                    ui.add_space(8.0);
                }
            }
        }

        self.save_thumbs = thumbs;
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("SAVE FOLDER")
                    .size(9.0)
                    .strong()
                    .color(theme::muted()),
            );
            ui.label(
                RichText::new(self.paths.saves_dir().display().to_string())
                    .size(10.0)
                    .color(theme::muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("OPEN SAVES FOLDER").clicked() {
                    update::open_folder(&self.paths.saves_dir());
                }
            });
        });
    }

    fn profile_combo(&mut self, ui: &mut Ui) {
        let mut profile = self.profile;
        ui.horizontal(|ui| {
            ui.add_sized(
                [100.0, 24.0],
                Label::new(RichText::new("Profile").color(theme::muted())),
            );
            ComboBox::from_id_salt("xeis-profile")
                .selected_text(match profile {
                    Profile::SeriesS => "Xbox Series S (default)",
                    Profile::SeriesX => "Xbox Series X",
                })
                .width(230.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut profile, Profile::SeriesS, "Xbox Series S (default)");
                    ui.selectable_value(&mut profile, Profile::SeriesX, "Xbox Series X");
                });
        });
        if profile != self.profile {
            self.profile = profile;
            self.save_cfg();
        }
    }

    fn settings_tab(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let mut settings = std::mem::take(&mut self.settings);
        let mut menu = std::mem::take(&mut self.menu);
        let mut save = false;
        let mut apply = false;
        let mut browse_game = false;

        section(ui, "DISPLAY", |ui| {
            combo(
                ui,
                &mut settings,
                "resolution",
                "Resolution",
                &[
                    "default",
                    "3840x2160",
                    "5120x1440",
                    "3440x1440",
                    "2560x1440",
                    "1920x1080",
                    "1664x936",
                    "1280x720",
                ],
            );
            combo(
                ui,
                &mut settings,
                "upscaler",
                "Upscaler",
                &["default", "off", "dlss", "fsr", "dittosr"],
            );
            combo(
                ui,
                &mut settings,
                "upscaler_mode",
                "Upscaler mode",
                &[
                    "default",
                    "native",
                    "ultra quality",
                    "quality",
                    "balanced",
                    "performance",
                    "ultra performance",
                ],
            );
            combo(
                ui,
                &mut settings,
                "frame_generation",
                "Frame generation",
                &["default", "off", "2x", "3x", "4x", "5x", "6x"],
            );
            combo(
                ui,
                &mut settings,
                "frame_generator",
                "Frame generator",
                &["default", "dlss", "fsr", "mvfg", "ditto"],
            );
            combo(
                ui,
                &mut settings,
                "texture_detail",
                "Texture detail",
                &["default", "full", "1 level down", "2 levels down"],
            );
        });

        section(ui, "QUALITY", |ui| {
            for (key, label) in [
                ("reflection_quality", "Reflections"),
                ("volumetrics_quality", "Volumetrics"),
                ("mirror_quality", "Mirrors"),
                ("directional_shadow_quality", "Sun shadows"),
                ("local_shadow_quality", "Local shadows"),
                ("global_illumination_quality", "Global illumination"),
                ("water_quality", "Water"),
                ("particle_quality", "Particles"),
            ] {
                combo(
                    ui,
                    &mut settings,
                    key,
                    label,
                    &["default", "low", "medium", "high", "ultra"],
                );
            }
            combo(
                ui,
                &mut settings,
                "rt_directional_shadows",
                "RT sun shadows",
                &["default", "off", "low", "medium", "high", "ultra"],
            );
            combo(
                ui,
                &mut settings,
                "rt_local_shadows",
                "RT local shadows",
                &["default", "off", "low", "medium", "high", "ultra"],
            );
            combo(
                ui,
                &mut settings,
                "ssro_sample_count",
                "SSRO samples",
                &["default", "1", "2", "4", "8"],
            );
            combo(
                ui,
                &mut settings,
                "water_reflection_res_x",
                "Water reflection X",
                &["default", "256", "512", "1024", "2048"],
            );
            combo(
                ui,
                &mut settings,
                "water_reflection_res_y",
                "Water reflection Y",
                &["default", "128", "256", "512", "1024"],
            );
        });

        section(ui, "OVERLAY", |ui| {
            combo(
                ui,
                &mut menu,
                "perf_overlay",
                "Performance overlay",
                &["off", "mini", "full"],
            );
            check_row(
                ui,
                &mut menu,
                "cpu_overlay",
                "CPU use in F9 panel",
                "1",
                "0",
                false,
            );
            combo(
                ui,
                &mut menu,
                "panel_corner",
                "Panel corner",
                &["top-left", "top-right", "bottom-left", "bottom-right"],
            );
            slider_row(ui, &mut menu, "panel_opacity", "Panel opacity", 0, 100);
            slider_row(ui, &mut menu, "panel_scale", "Panel scale", 50, 150);
            check_row(ui, &mut menu, "panel_average", "Average FPS (AVG)", "1", "0", true);
            check_row(
                ui,
                &mut menu,
                "panel_small_detail",
                "Frame time + 1% low",
                "1",
                "0",
                true,
            );
        });

        section(ui, "GAME FOLDER", |ui| {
            let game_ready = self.paths.game_ready();
            let game_path = self.paths.game_dir();
            ui.horizontal(|ui| {
                status_dot(ui, game_ready);
                ui.label(
                    RichText::new("Game location")
                        .size(12.0)
                        .strong()
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new(if game_ready { "Ready" } else { "Not set" })
                        .size(10.0)
                        .color(if game_ready {
                            theme::green()
                        } else {
                            theme::orange()
                        }),
                );
            });
            ui.label(
                RichText::new(if game_path.is_empty() {
                    "Choose the folder that contains game_scarlett_master.exe.".to_owned()
                } else {
                    game_path.clone()
                })
                .size(11.0)
                .color(theme::muted()),
            );
            ui.horizontal(|ui| {
                if folder_button(ui, "Set the game folder").clicked() {
                    browse_game = true;
                }
                if ui
                    .add_enabled(game_ready, Button::new("OPEN GAME FOLDER"))
                    .clicked()
                {
                    update::open_folder(Path::new(&game_path));
                }
            });
            ui.add_space(8.0);
            text_path(ui, "Test package", &mut self.paths_test);
            text_path(ui, "Assets root", &mut self.paths_assets);
            text_path(ui, "Data folder", &mut self.paths_data);
            ui.label(
                RichText::new("Assets root is the folder that holds logos/ and backgrounds/. Leave a field empty to auto-detect.")
                    .size(10.0)
                    .color(theme::muted()),
            );
            if ui.button("APPLY PATHS").clicked() {
                apply = true;
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .add(Button::new(RichText::new("SAVE SETTINGS").strong()).fill(theme::pink()))
                .clicked()
            {
                save = true;
            }
            if ui.button("RELOAD FROM DISK").clicked() {
                settings = IniDoc::load(&self.paths.settings());
                menu = IniDoc::load(&self.paths.menu_style());
                self.status = "Settings reloaded.".to_owned();
            }
            if ui.button("OPEN DATA").clicked() {
                update::open_folder(&self.paths.data_dir);
            }
        });

        advanced_section(
            ui,
            "ADVANCED: EDIT EVERY SETTINGS KEY",
            "Every key in settings.ini. Enumerated values get a dropdown; paths and ranges stay editable text.",
            "xeis-advanced",
            |ui| advanced_rows(ui, &mut settings, true),
        );

        advanced_section(
            ui,
            "ADVANCED: MENU / OVERLAY KEYS",
            "Every key in menu_style.ini. Known choices get a dropdown.",
            "xeis-advanced-menu",
            |ui| advanced_rows(ui, &mut menu, false),
        );

        self.settings = settings;
        self.menu = menu;
        if browse_game {
            self.choose_game_folder();
        }
        if apply {
            self.apply_paths(ctx);
        } else if save {
            self.save_settings();
        }
    }

    fn performance_tab(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let mut options = std::mem::take(&mut self.options);
        let mut tune = std::mem::take(&mut self.tune);
        let mut save = false;
        let mut prewarm = false;

        section(ui, "STREAMING / BUFFER", |ui| {
            combo(ui, &mut options, "frame_rate", "Frame rate cap", &["30", "40", "60"]);
            text_row(ui, &mut options, "stream_budget", "Stream budget (MB)");
            text_row(ui, &mut options, "streamline_dir", "Streamline folder");
            ui.label(
                RichText::new("Series S uses 3977 MB, Series X 6236 MB. 2800 is the current test value. 'default' keeps the game's own budget.")
                    .size(10.0)
                    .color(theme::muted()),
            );
            text_row(ui, &mut tune, "kept_mips_mb", "Kept mips (MB)");
            combo(
                ui,
                &mut tune,
                "texture_at_cache",
                "Texture AT cache",
                &["0", "1"],
            );
        });

        section(ui, "FRAME PREP", |ui| {
            text_row(ui, &mut tune, "pipeline_wait_ms", "Pipeline wait (ms)");
            combo(
                ui,
                &mut tune,
                "mip_bias",
                "Mip bias",
                &["auto-soft", "0", "default"],
            );
            check_row(ui, &mut tune, "audio_lock", "Lock audio heap", "1", "0", true);
            check_row(
                ui,
                &mut tune,
                "record_priority",
                "High record priority",
                "1",
                "0",
                true,
            );
        });

        section(ui, "EXTRAS", |ui| {
            check_row(ui, &mut tune, "trainer", "Trainer", "1", "0", false);
            check_row(ui, &mut tune, "hdr", "HDR", "1", "0", false);
            ui.label(
                RichText::new("These values are written to launcher.ini and read by bin/launch.ps1 at each start.")
                    .size(10.0)
                    .color(theme::muted()),
            );
        });

        ui.horizontal(|ui| {
            if ui
                .add(Button::new(RichText::new("SAVE PERFORMANCE").strong()).fill(theme::pink()))
                .clicked()
            {
                save = true;
            }
            if ui.button("PREWARM SHADERS").clicked() {
                prewarm = true;
            }
            if ui.button("OPEN LOGS").clicked() {
                update::open_folder(&logs_dir(&self.paths));
            }
            if ui.button("SAFE DEFAULTS").clicked() {
                options.set("frame_rate", "60");
                options.set("stream_budget", "2800");
                tune.set("kept_mips_mb", "256");
                tune.set("texture_at_cache", "0");
                tune.set("pipeline_wait_ms", "8");
                tune.set("mip_bias", "auto-soft");
                tune.set("audio_lock", "1");
                tune.set("record_priority", "1");
                tune.set("trainer", "0");
                tune.set("hdr", "0");
                save = true;
                self.status = "Safe defaults selected. Save to apply.".to_owned();
            }
        });

        self.options = options;
        self.tune = tune;
        if save {
            self.save_all();
        }
        if prewarm {
            self.launch(true, ctx);
        }
    }

    fn keys_tab(&mut self, ui: &mut Ui) {
        let mut controls = std::mem::take(&mut self.controls);
        let keys = controls.keys();
        theme::glass().show(ui, |ui| {
            ui.label(
                RichText::new("KEYBOARD + MOUSE")
                    .size(11.0)
                    .strong()
                    .color(theme::muted()),
            );
            ui.label(
                RichText::new("Click SET and press a key. Comma-separated alternatives are allowed: W, UP.")
                    .size(10.0)
                    .color(theme::muted()),
            );
            ui.add_space(4.0);
            ScrollArea::vertical()
                .id_salt("xeis-keys-scroll")
                .max_height(500.0)
                .show(ui, |ui| {
                    for key in &keys {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [190.0, 24.0],
                                Label::new(RichText::new(pretty_key(key)).color(theme::muted())),
                            );
                            let mut value = controls.get_or(key, "");
                            if ui
                                .add(TextEdit::singleline(&mut value).desired_width(210.0))
                                .changed()
                            {
                                controls.set(key, value);
                            }
                            let active = self.capture.as_deref() == Some(key.as_str());
                            let button = Button::new(if active { "PRESS KEY" } else { "SET" })
                                .fill(if active { theme::pink() } else { Color32::TRANSPARENT });
                            if ui.add(button).clicked() {
                                self.capture = Some(key.clone());
                            }
                            if active && ui.button("CANCEL").clicked() {
                                self.capture = None;
                            }
                        });
                    }
                });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .add(Button::new(RichText::new("SAVE KEYBINDS").strong()).fill(theme::pink()))
                .clicked()
            {
                if let Err(error) = controls.save(&self.paths.controls()) {
                    self.status = format!("Could not save keybinds: {error}");
                } else {
                    self.status = "Keybinds saved.".to_owned();
                }
            }
            if ui.button("RELOAD").clicked() {
                controls = IniDoc::load(&self.paths.controls());
                self.status = "Keybinds reloaded.".to_owned();
            }
            if ui.button("OPEN FOLDER").clicked() {
                update::open_folder(&self.paths.test_dir);
            }
        });
        self.controls = controls;
    }

    fn mfg_tab(&mut self, ui: &mut Ui) {
        let mut mfg = std::mem::take(&mut self.mfg);
        let mut mfg_ui = std::mem::take(&mut self.mfg_ui);
        if !mfg.is_object() {
            mfg = json!({});
        }
        let mut apply = false;
        let mut install_mfg = false;
        let mut install_streamline = false;
        let mut toggle_streamline = false;
        let mut open_mfg = false;
        let mut open_streamline = false;
        let mfg_ready = self.mfg_ready();
        let streamline_ready = self.streamline_ready();
        let streamline_path = self.streamline_path();
        let installing = self.install_rx.is_some();
        let install_status = self.install_status.clone();
        let install_progress = self.install_progress;
        let install_label = match self.install_kind {
            Some(InstallKind::Mfg) => "MFG Unlocker",
            Some(InstallKind::Streamline) => "NVIDIA Streamline",
            None => "",
        };

        section(ui, "COMPONENTS", |ui| {
            let mfg_detail = if mfg_ready {
                self.paths.mfg_dll().display().to_string()
            } else {
                "Not found. MFG needs this DLL.".to_owned()
            };
            component_status(ui, "MFG Unlocker", mfg_ready, &mfg_detail);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !installing,
                        Button::new(if mfg_ready {
                            "UPDATE MFG UNLOCKER"
                        } else {
                            "INSTALL MFG UNLOCKER"
                        })
                        .fill(if mfg_ready {
                            Color32::TRANSPARENT
                        } else {
                            theme::pink()
                        }),
                    )
                    .clicked()
                {
                    install_mfg = true;
                }
                if mfg_ready && ui.button("OPEN FOLDER").clicked() {
                    open_mfg = true;
                }
            });
            ui.hyperlink_to(
                "Source: dashdogy/MFG-Unlocker",
                format!("https://github.com/{}", install::MFG_REPO),
            );

            ui.add_space(12.0);
            let streamline_detail = if streamline_ready {
                streamline_path.display().to_string()
            } else {
                "Not installed. Optional.".to_owned()
            };
            component_status(ui, "NVIDIA Streamline", streamline_ready, &streamline_detail);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !installing,
                        Button::new(if streamline_ready {
                            "UPDATE STREAMLINE"
                        } else {
                            "INSTALL STREAMLINE"
                        })
                        .fill(if streamline_ready {
                            Color32::TRANSPARENT
                        } else {
                            theme::pink()
                        }),
                    )
                    .clicked()
                {
                    install_streamline = true;
                }
                if streamline_ready && ui.button("OPEN FOLDER").clicked() {
                    open_streamline = true;
                }
            });
            ui.label(
                RichText::new("The Streamline SDK download is large (about 276 MB).")
                    .size(10.0)
                    .color(theme::muted()),
            );
            ui.hyperlink_to(
                "Source: NVIDIA-RTX/Streamline",
                format!("https://github.com/{}", install::STREAMLINE_REPO),
            );
            // A missing folder must not lock the user out of own pacing. Let an
            // already-selected Streamline be turned off, but do not select a
            // folder that is not installed.
            let can_toggle_streamline = !installing && (streamline_ready || self.streamline_on);
            if ui
                .add_enabled(
                    can_toggle_streamline,
                    egui::Checkbox::new(&mut self.streamline_on, "Use NVIDIA Streamline"),
                )
                .changed()
            {
                toggle_streamline = true;
            }
            ui.label(
                RichText::new("Own pacing is the default. Streamline is optional; install it here if you want it.")
                    .size(10.0)
                    .color(theme::muted()),
            );
            if self.streamline_on && !streamline_ready {
                ui.label(
                    RichText::new("Streamline is selected but not installed. The game will not start until it is installed.")
                        .size(10.0)
                        .color(theme::orange()),
                );
            }
            if installing {
                if !install_label.is_empty() {
                    ui.label(
                        RichText::new(format!("Installing {install_label}..."))
                            .size(10.0)
                            .color(theme::orange()),
                    );
                }
                let (done, total) = install_progress;
                let fraction = if total > 0 {
                    done as f32 / total as f32
                } else {
                    0.0
                };
                ui.add(ProgressBar::new(fraction).show_percentage());
            }
            if !install_status.is_empty() {
                ui.label(
                    RichText::new(&install_status)
                        .size(10.0)
                        .color(theme::muted()),
                );
            }
            ui.label(
                RichText::new("Close the game before installing or updating a DLL.")
                    .size(10.0)
                    .color(theme::orange()),
            );
        });

        section(ui, "MFG SETTINGS", |ui| {
            if ui
                .add_enabled(
                    mfg_ready,
                    egui::Checkbox::new(
                        &mut self.mfg_on,
                        "Enable -Mfg when the launcher starts the game",
                    ),
                )
                .changed()
            {
                self.save_cfg();
            }
            if !mfg_ready {
                ui.label(
                    RichText::new("MFG Unlocker is not installed. Use INSTALL above, or press APPLY MFG to download it.")
                        .size(10.0)
                        .color(theme::orange()),
                );
            }
            ui.label(
                RichText::new("MFG uses the DLL in bin/mfg-unlocker. Turn the game's Frame generation on in F10.")
                    .size(10.0)
                    .color(theme::muted()),
            );
            ui.add_space(8.0);
            let mut multiplier = mfg
                .get("multiplier")
                .and_then(Value::as_i64)
                .unwrap_or(2);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 24.0],
                    Label::new(RichText::new("Multiplier").color(theme::muted())),
                );
                ComboBox::from_id_salt("xeis-mfg-mult")
                    .selected_text(format!("{multiplier}x"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut multiplier, 2, "2x");
                        ui.selectable_value(&mut multiplier, 3, "3x");
                        ui.selectable_value(&mut multiplier, 4, "4x");
                    });
            });
            let mut follow = mfg
                .get("followGame")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            ui.checkbox(&mut follow, "Follow the game's frame rate");
            let mut vsync = mfg.get("vsyncMode").and_then(Value::as_i64).unwrap_or(0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 24.0],
                    Label::new(RichText::new("VSync mode").color(theme::muted())),
                );
                ComboBox::from_id_salt("xeis-mfg-vsync")
                    .selected_text(vsync.to_string())
                    .show_ui(ui, |ui| {
                        for value in 0..=3 {
                            ui.selectable_value(&mut vsync, value, value.to_string());
                        }
                    });
            });
            let mut reflex = mfg
                .get("reflexFrameLimitFps")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let mut preset = mfg.get("dlssgPreset").and_then(Value::as_i64).unwrap_or(0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 24.0],
                    Label::new(RichText::new("Reflex FPS limit").color(theme::muted())),
                );
                ui.add(egui::DragValue::new(&mut reflex).range(0..=240));
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 24.0],
                    Label::new(RichText::new("DLSS-G preset").color(theme::muted())),
                );
                ui.add(egui::DragValue::new(&mut preset).range(0..=10));
            });
            mfg["multiplier"] = json!(multiplier);
            mfg["followGame"] = json!(follow);
            mfg["mode"] = json!(if follow { "follow" } else { "fixed" });
            mfg["vsyncMode"] = json!(vsync);
            mfg["reflexFrameLimitFps"] = json!(reflex);
            mfg["dlssgPreset"] = json!(preset);
            mfg_ui.set("Multiplier", multiplier.to_string());
            mfg_ui.set("FollowGameMode", if follow { "1" } else { "0" });
            mfg_ui.set("DynamicMode", if follow { "0" } else { "1" });
            mfg_ui.set("DynamicTargetFrameRate", reflex.to_string());
            ui.add_space(8.0);
            if ui
                .add(Button::new(RichText::new("APPLY MFG").strong()).fill(theme::pink()))
                .clicked()
            {
                apply = true;
            }
            if ui.button("OPEN MFG FOLDER").clicked() {
                open_mfg = true;
            }
        });

        self.mfg = mfg;
        self.mfg_ui = mfg_ui;
        if toggle_streamline {
            self.save_tune();
        }
        if apply {
            self.save_all();
            if !mfg_ready {
                install_mfg = true;
            }
        }
        if open_mfg {
            let folder = self
                .paths
                .mfg_dll()
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.paths.test_dir.join("bin/mfg-unlocker"));
            update::open_folder(&folder);
        }
        if open_streamline {
            update::open_folder(&streamline_path);
        }
        if install_mfg {
            self.start_install(InstallKind::Mfg);
        }
        if install_streamline {
            self.start_install(InstallKind::Streamline);
        }
    }

    fn updates_tab(&mut self, ui: &mut Ui) {
        let mut check = false;
        let mut download = false;
        section(ui, "UPDATES", |ui| {
            ui.label(
                RichText::new(format!("Repository: {REPO}"))
                    .size(10.0)
                    .color(theme::muted()),
            );
            ui.label(
                RichText::new(format!("Installed launcher: v{VERSION}"))
                    .size(10.0)
                    .color(theme::muted()),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(if self.checking { "CHECKING..." } else { "CHECK FOR UPDATES" }).fill(theme::pink()))
                    .clicked()
                {
                    check = true;
                }
                if ui.button("OPEN RELEASES PAGE").clicked() {
                    update::open_url(&format!("https://github.com/{REPO}/releases"));
                }
                if self.checking {
                    ui.spinner();
                }
            });
            ui.label(
                RichText::new(&self.update_status)
                    .size(10.0)
                    .color(theme::muted()),
            );
            if self.downloading {
                let (done, total) = self.progress;
                let fraction = if total > 0 {
                    done as f32 / total as f32
                } else {
                    0.0
                };
                ui.add(ProgressBar::new(fraction).show_percentage());
            }
            if let Some(path) = &self.downloaded {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Saved: {}", path.display()))
                        .size(10.0)
                        .color(theme::cyan()),
                );
                if ui.button("OPEN DOWNLOAD FOLDER").clicked() {
                    update::open_folder(path.parent().unwrap_or(path));
                }
            }
        });

        if let Some(release) = self.release.clone() {
            section(ui, "LATEST RELEASE", |ui| {
                ui.label(
                    RichText::new(format!("{}  //  {}", release.tag, release.name))
                        .size(14.0)
                        .strong()
                        .color(theme::text()),
                );
                if !release.assets.is_empty() {
                    let selected = release
                        .assets
                        .get(self.selected_asset)
                        .map(|a| a.name.clone())
                        .unwrap_or_default();
                    ComboBox::from_id_salt("xeis-update-asset")
                        .selected_text(selected)
                        .width(360.0)
                        .show_ui(ui, |ui| {
                            for (index, asset) in release.assets.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.selected_asset,
                                    index,
                                    asset.name.clone(),
                                );
                            }
                        });
                    if ui
                        .add(Button::new("DOWNLOAD").fill(theme::pink()))
                        .clicked()
                    {
                        download = true;
                    }
                }
                if !release.body.is_empty() {
                    ui.add_space(6.0);
                    let notes: String = release.body.lines().take(36).collect::<Vec<_>>().join("\n");
                    ui.label(RichText::new(notes).size(10.0).color(theme::muted()));
                }
                if ui.button("OPEN RELEASE IN BROWSER").clicked() {
                    update::open_url(&release.html_url);
                }
            });
        }

        if check {
            self.start_update_check();
        }
        if download {
            self.download_selected();
        }
    }

    fn update_available(&self) -> bool {
        self.release.as_ref().is_some_and(|release| {
            release.tag.trim_start_matches('v') != VERSION
        })
    }
}

impl Drop for LauncherApp {
    fn drop(&mut self) {
        self.finish_session();
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|input| input.time);
        self.poll_game(ctx);
        self.poll_updates();
        self.poll_install(ctx);
        self.handle_capture(ctx);
        self.bg.update(ctx, now);
        self.bg.draw(ctx);
        self.header(ctx);
        self.nav(ctx);
        self.status_bar(ctx);
        let page_fill = if self.tab == Tab::Saves {
            Color32::from_rgba_premultiplied(8, 6, 12, 244)
        } else {
            Color32::TRANSPARENT
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(page_fill).inner_margin(Margin::same(22)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt("xeis-main-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.tab {
                        Tab::Play => self.home(ui, ctx),
                        Tab::Saves => self.saves_tab(ui, ctx),
                        Tab::Settings => self.settings_tab(ui, ctx),
                        Tab::Performance => self.performance_tab(ui, ctx),
                        Tab::Keys => self.keys_tab(ui),
                        Tab::Mfg => self.mfg_tab(ui),
                        Tab::Updates => self.updates_tab(ui),
                    });
            });
        if self.game.is_some()
            || self.checking
            || self.downloading
            || self.capture.is_some()
            || self.install_rx.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    theme::glass().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new(title)
                .size(11.0)
                .strong()
                .color(theme::pink()),
        );
        ui.add_space(2.0);
        add(ui);
    });
    ui.add_space(10.0);
}

fn badge(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(Color32::from_black_alpha(90))
        .stroke(Stroke::new(1.0_f32, color))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(8.0).strong().color(color));
        });
}

fn save_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    save: &SaveInfo,
    thumbs: &mut HashMap<PathBuf, Option<egui::TextureHandle>>,
    fallback: &Option<egui::TextureHandle>,
    featured: bool,
) {
    let mut frame = theme::card();
    if featured {
        frame = frame
            .fill(Color32::from_rgba_premultiplied(24, 16, 22, 220))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(255, 158, 82, 150)));
    }
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        if featured {
            let preview_width = (ui.available_width() * 0.4).clamp(210.0, 280.0);
            let preview_height = preview_width * 9.0 / 16.0;
            ui.horizontal_top(|ui| {
                save_preview(ui, ctx, save, thumbs, fallback, preview_width, preview_height);
                ui.add_space(12.0);
                ui.vertical(|ui| save_info(ui, save, true));
            });
        } else {
            let preview_width = ui.available_width();
            let preview_height = (preview_width * 0.42).clamp(96.0, 124.0);
            save_preview(ui, ctx, save, thumbs, fallback, preview_width, preview_height);
            ui.add_space(8.0);
            save_info(ui, save, false);
        }
    });
}

fn save_preview(
    ui: &mut Ui,
    ctx: &egui::Context,
    save: &SaveInfo,
    thumbs: &mut HashMap<PathBuf, Option<egui::TextureHandle>>,
    fallback: &Option<egui::TextureHandle>,
    width: f32,
    height: f32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(8),
        Color32::from_rgb(22, 18, 30),
    );

    let texture = save
        .thumb
        .as_ref()
        .and_then(|path| save_texture(ctx, path, thumbs));
    if let Some(texture) = texture.as_ref().or(fallback.as_ref()) {
        let uv = cover_uv(texture.size_vec2(), rect.size());
        painter.image(texture.id(), rect, uv, Color32::WHITE);
    } else {
        let cx = rect.center().x;
        let cy = rect.center().y;
        let icon = Rect::from_center_size(egui::pos2(cx, cy - 10.0), egui::vec2(22.0, 26.0));
        painter.rect_stroke(
            icon,
            egui::CornerRadius::same(3),
            Stroke::new(1.5_f32, Color32::from_white_alpha(100)),
            egui::StrokeKind::Inside,
        );
        painter.line_segment(
            [
                egui::pos2(icon.left() + 5.0, icon.top() + 9.0),
                egui::pos2(icon.right() - 5.0, icon.top() + 9.0),
            ],
            Stroke::new(1.2_f32, Color32::from_white_alpha(100)),
        );
        painter.text(
            egui::pos2(cx, cy + 20.0),
            egui::Align2::CENTER_CENTER,
            "NO PREVIEW",
            egui::FontId::proportional(8.0),
            theme::muted(),
        );
    }
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        Stroke::new(
            1.0_f32,
            if save.autosave {
                Color32::from_rgba_premultiplied(255, 158, 82, 120)
            } else {
                Color32::from_white_alpha(26)
            },
        ),
        egui::StrokeKind::Inside,
    );
}

fn save_info(ui: &mut Ui, save: &SaveInfo, featured: bool) {
    ui.horizontal(|ui| {
        if save.autosave {
            badge(ui, "AUTOSAVE", theme::orange());
        }
        if let Some(percent) = save.percent.filter(|percent| *percent > 0) {
            badge(ui, &format!("{percent}% COMPLETE"), theme::pink());
        }
    });
    ui.label(
        RichText::new(&save.title)
            .size(if featured { 23.0 } else { 17.0 })
            .strong()
            .color(theme::text()),
    );
    if featured && save.autosave {
        ui.label(
            RichText::new("Latest state. The game writes this one itself.")
                .size(10.0)
                .color(theme::muted()),
        );
    }
    ui.add_space(2.0);
    let mut meta = Vec::new();
    meta.push(modified_label(save.modified));
    meta.push(saves::format_size(save.size));
    ui.label(
        RichText::new(meta.join(" · "))
            .size(10.0)
            .color(theme::muted()),
    );
    ui.label(
        RichText::new(format!("{} · v{}", save.slot(), save.version))
            .size(9.0)
            .color(theme::muted()),
    );
}

fn save_texture(
    ctx: &egui::Context,
    path: &Path,
    thumbs: &mut HashMap<PathBuf, Option<egui::TextureHandle>>,
) -> Option<egui::TextureHandle> {
    if let Some(cached) = thumbs.get(path) {
        return cached.clone();
    }
    let name = format!("save-thumb-{}", path.display());
    let texture = theme::load_texture(ctx, path, 900, &name);
    thumbs.insert(path.to_path_buf(), texture.clone());
    texture
}

fn cover_uv(texture: egui::Vec2, frame: egui::Vec2) -> Rect {
    let mut uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    if texture.x <= 0.0 || texture.y <= 0.0 || frame.x <= 0.0 || frame.y <= 0.0 {
        return uv;
    }
    let texture_ratio = texture.x / texture.y;
    let frame_ratio = frame.x / frame.y;
    if texture_ratio > frame_ratio {
        let visible = frame_ratio / texture_ratio;
        uv.min.x = (1.0 - visible) / 2.0;
        uv.max.x = (1.0 + visible) / 2.0;
    } else {
        let visible = texture_ratio / frame_ratio;
        uv.min.y = (1.0 - visible) / 2.0;
        uv.max.y = (1.0 + visible) / 2.0;
    }
    uv
}

fn modified_label(time: SystemTime) -> String {
    let seconds = SystemTime::now()
        .duration_since(time)
        .unwrap_or_default()
        .as_secs();
    match seconds {
        0..=59 => "just now".to_owned(),
        60..=3_599 => format!("{} min ago", seconds / 60),
        3_600..=86_399 => format!("{} h ago", seconds / 3_600),
        86_400..=604_799 => format!("{} days ago", seconds / 86_400),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

fn quick_card(ui: &mut Ui, title: &str, value: &str) {
    theme::card().show(ui, |ui| {
        ui.label(RichText::new(title).size(10.0).strong().color(theme::muted()));
        ui.label(
            RichText::new(if value.is_empty() { "-" } else { value })
                .size(12.0)
                .color(theme::text()),
        );
    });
}

fn game_card(ui: &mut Ui, path: &str, ready: bool) -> bool {
    let mut picked = false;
    theme::card().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("GAME").size(10.0).strong().color(theme::muted()));
                ui.horizontal(|ui| {
                    status_dot(ui, ready);
                    ui.label(
                        RichText::new(if ready { "Ready" } else { "Not set" })
                            .size(10.0)
                            .color(if ready { theme::green() } else { theme::orange() }),
                    );
                });
                ui.label(
                    RichText::new(if path.is_empty() {
                        "Choose the game folder"
                    } else {
                        path
                    })
                    .size(12.0)
                    .color(if ready { theme::text() } else { theme::muted() }),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if folder_button(ui, "Set the game folder").clicked() {
                    picked = true;
                }
            });
        });
    });
    picked
}

fn status_dot(ui: &mut Ui, ready: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter().circle_filled(
        rect.center(),
        4.0,
        if ready { theme::green() } else { theme::orange() },
    );
}

fn component_status(ui: &mut Ui, title: &str, ready: bool, detail: &str) {
    ui.horizontal(|ui| {
        status_dot(ui, ready);
        ui.label(
            RichText::new(title)
                .size(12.0)
                .strong()
                .color(theme::text()),
        );
        ui.label(
            RichText::new(if ready { "Ready" } else { "Not found" })
                .size(10.0)
                .color(if ready { theme::green() } else { theme::orange() }),
        );
    });
    if !detail.is_empty() {
        ui.label(
            RichText::new(detail)
                .size(10.0)
                .color(theme::muted()),
        );
    }
}

fn folder_button(ui: &mut Ui, hint: &str) -> egui::Response {
    let size = egui::vec2(40.0, 38.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if response.hovered() {
        Color32::from_rgba_premultiplied(78, 58, 66, 235)
    } else {
        Color32::from_rgba_premultiplied(42, 30, 42, 210)
    };
    let x = rect.left() + 10.0;
    let y = rect.top() + 9.0;
    let back = Rect::from_min_size(egui::pos2(x, y + 2.0), egui::vec2(20.0, 16.0));
    let tab = Rect::from_min_size(egui::pos2(x, y), egui::vec2(9.0, 6.0));
    let front = Rect::from_min_size(egui::pos2(x, y + 6.0), egui::vec2(20.0, 12.0));
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(9), fill);
    painter.rect_filled(back, egui::CornerRadius::same(3), Color32::from_rgb(194, 112, 58));
    painter.rect_filled(tab, egui::CornerRadius::same(2), Color32::from_rgb(194, 112, 58));
    painter.rect_filled(front, egui::CornerRadius::same(3), theme::orange());
    painter.line_segment(
        [egui::pos2(x + 3.0, y + 11.0), egui::pos2(x + 17.0, y + 11.0)],
        egui::Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(70, 30, 20, 120)),
    );
    response.on_hover_text(hint)
}

#[cfg(windows)]
fn pick_folder(title: &str) -> Option<PathBuf> {
    let title = title.replace('\'', "''");
    let script = format!(
        r#"Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = '{title}'; $d.ShowNewFolderButton = $false; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ [Console]::Out.Write($d.SelectedPath) }}"#
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(not(windows))]
fn pick_folder(_title: &str) -> Option<PathBuf> {
    None
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        fixed_label(ui, 220.0, 28.0, label, 12.5, theme::muted());
        add(ui);
    });
    ui.add_space(1.0);
}

fn fixed_label(ui: &mut Ui, width: f32, height: f32, text: &str, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(size),
        color,
    );
}

fn combo(ui: &mut Ui, doc: &mut IniDoc, key: &str, label: &str, options: &[&str]) {
    let current = doc.get_or(key, options.first().copied().unwrap_or(""));
    let mut options: Vec<String> = options.iter().map(|value| (*value).to_owned()).collect();
    if !current.is_empty() && !options.iter().any(|value| value == &current) {
        options.insert(0, current.clone());
    }
    let mut selected = current.clone();
    row(ui, label, |ui| {
        ComboBox::from_id_salt(format!("xeis-combo-{key}"))
            .selected_text(if selected.is_empty() {
                "default".to_owned()
            } else {
                selected.clone()
            })
            .width(ui.available_width().min(400.0))
            .show_ui(ui, |ui| {
                for option in &options {
                    ui.selectable_value(&mut selected, option.clone(), option);
                }
            });
    });
    if selected != current {
        doc.set(key, selected);
    }
}

fn text_row(ui: &mut Ui, doc: &mut IniDoc, key: &str, label: &str) {
    let old = doc.get_or(key, "");
    let mut value = old.clone();
    row(ui, label, |ui| {
        ui.add_sized(
            [ui.available_width().min(400.0), 26.0],
            TextEdit::singleline(&mut value),
        );
    });
    if value != old {
        doc.set(key, value);
    }
}

fn advanced_section(
    ui: &mut Ui,
    title: &str,
    note: &str,
    id: &str,
    add: impl FnOnce(&mut Ui),
) {
    ui.add_space(8.0);
    egui::CollapsingHeader::new(
        RichText::new(title)
            .size(13.0)
            .strong()
            .color(theme::text()),
    )
    .id_salt(id)
    .show(ui, |ui| {
        ui.label(RichText::new(note).size(12.0).color(theme::muted()));
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(Color32::from_rgba_premultiplied(12, 9, 16, 170))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                add(ui);
            });
    });
}

fn advanced_rows(ui: &mut Ui, doc: &mut IniDoc, settings_doc: bool) {
    let keys = doc.keys();
    egui::Grid::new(if settings_doc {
        "xeis-advanced-grid"
    } else {
        "xeis-advanced-menu-grid"
    })
    .num_columns(2)
    .spacing([18.0, 7.0])
    .show(ui, |ui| {
        for key in keys {
            fixed_label(ui, 280.0, 26.0, &pretty_key(&key), 12.0, theme::text());
            let options = if settings_doc {
                doc.options_for(&key)
            } else {
                menu_options(&key)
            };
            advanced_value(ui, doc, &key, options);
            ui.end_row();
        }
    });
}

fn advanced_value(ui: &mut Ui, doc: &mut IniDoc, key: &str, mut options: Vec<String>) {
    let current = doc.get_or(key, "");
    if options.is_empty() {
        let mut value = current.clone();
        ui.add_sized(
            [ui.available_width().min(400.0), 26.0],
            TextEdit::singleline(&mut value),
        );
        if value != current {
            doc.set(key, value);
        }
        return;
    }
    if !current.is_empty() && !options.iter().any(|value| value == &current) {
        options.insert(0, current.clone());
    }
    let mut selected = current.clone();
    ComboBox::from_id_salt(format!("xeis-advanced-{key}"))
        .selected_text(if selected.is_empty() {
            "default".to_owned()
        } else {
            selected.clone()
        })
        .width(ui.available_width().min(400.0))
        .show_ui(ui, |ui| {
            for option in &options {
                ui.selectable_value(&mut selected, option.clone(), option);
            }
        });
    if selected != current && !selected.is_empty() {
        doc.set(key, selected);
    }
}

fn menu_options(key: &str) -> Vec<String> {
    let values = match key.to_ascii_lowercase().as_str() {
        "mfg_unlocker" | "panel_average" | "panel_small_detail" | "cpu_overlay" => &["0", "1"][..],
        "perf_overlay" => &["off", "mini", "full"][..],
        "panel_corner" => &["top-left", "top-right", "bottom-left", "bottom-right"][..],
        _ => return Vec::new(),
    };
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn text_path(ui: &mut Ui, label: &str, value: &mut String) {
    row(ui, label, |ui| {
        ui.add_sized(
            [ui.available_width().min(400.0), 26.0],
            TextEdit::singleline(value),
        );
    });
}

fn check_row(
    ui: &mut Ui,
    doc: &mut IniDoc,
    key: &str,
    label: &str,
    on: &str,
    off: &str,
    default_on: bool,
) {
    let old = doc.get_or(key, if default_on { on } else { off });
    let mut checked = old == on || old == "1" || old.eq_ignore_ascii_case("on");
    row(ui, label, |ui| {
        ui.checkbox(&mut checked, "");
    });
    let value = if checked { on } else { off };
    if value != old {
        doc.set(key, value);
    }
}

fn slider_row(ui: &mut Ui, doc: &mut IniDoc, key: &str, label: &str, min: i32, max: i32) {
    let old = doc.get_or(key, &min.to_string());
    let mut value = old.parse::<i32>().unwrap_or(min).clamp(min, max);
    row(ui, label, |ui| {
        ui.add(egui::Slider::new(&mut value, min..=max));
    });
    let new = value.to_string();
    if new != old {
        doc.set(key, new);
    }
}

fn pretty_key(key: &str) -> String {
    let mut text = String::new();
    for word in key.replace('_', " ").split_whitespace() {
        let label = match word.to_ascii_lowercase().as_str() {
            "bvh" => "BVH",
            "cvv" => "CVV",
            "dlss" => "DLSS",
            "dlssg" => "DLSS-G",
            "dpad" => "D-pad",
            "ev" => "EV",
            "fsr" => "FSR",
            "fov" => "FOV",
            "gpu" => "GPU",
            "hdr" => "HDR",
            "hud" => "HUD",
            "lod" => "LOD",
            "msaa" => "MSAA",
            "nvidia" => "NVIDIA",
            "pgo" => "PGO",
            "rt" => "RT",
            "ssr" => "SSR",
            "ssro" => "SSRO",
            "taa" => "TAA",
            "vrs" => "VRS",
            _ => word,
        };
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(label);
    }
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    text
}

fn logs_dir(paths: &Paths) -> PathBuf {
    paths
        .data_dir
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("logs"))
        .unwrap_or_else(|| paths.test_dir.join("logs"))
}

const KEYMAP: &[(egui::Key, &str)] = &[
    (egui::Key::A, "A"),
    (egui::Key::B, "B"),
    (egui::Key::C, "C"),
    (egui::Key::D, "D"),
    (egui::Key::E, "E"),
    (egui::Key::F, "F"),
    (egui::Key::G, "G"),
    (egui::Key::H, "H"),
    (egui::Key::I, "I"),
    (egui::Key::J, "J"),
    (egui::Key::K, "K"),
    (egui::Key::L, "L"),
    (egui::Key::M, "M"),
    (egui::Key::N, "N"),
    (egui::Key::O, "O"),
    (egui::Key::P, "P"),
    (egui::Key::Q, "Q"),
    (egui::Key::R, "R"),
    (egui::Key::S, "S"),
    (egui::Key::T, "T"),
    (egui::Key::U, "U"),
    (egui::Key::V, "V"),
    (egui::Key::W, "W"),
    (egui::Key::X, "X"),
    (egui::Key::Y, "Y"),
    (egui::Key::Z, "Z"),
    (egui::Key::Num0, "0"),
    (egui::Key::Num1, "1"),
    (egui::Key::Num2, "2"),
    (egui::Key::Num3, "3"),
    (egui::Key::Num4, "4"),
    (egui::Key::Num5, "5"),
    (egui::Key::Num6, "6"),
    (egui::Key::Num7, "7"),
    (egui::Key::Num8, "8"),
    (egui::Key::Num9, "9"),
    (egui::Key::Space, "SPACE"),
    (egui::Key::Enter, "ENTER"),
    (egui::Key::Escape, "ESC"),
    (egui::Key::Tab, "TAB"),
    (egui::Key::Backspace, "BACKSPACE"),
    (egui::Key::Delete, "DELETE"),
    (egui::Key::ArrowUp, "UP"),
    (egui::Key::ArrowDown, "DOWN"),
    (egui::Key::ArrowLeft, "LEFT"),
    (egui::Key::ArrowRight, "RIGHT"),
    (egui::Key::F1, "F1"),
    (egui::Key::F2, "F2"),
    (egui::Key::F3, "F3"),
    (egui::Key::F4, "F4"),
    (egui::Key::F5, "F5"),
    (egui::Key::F6, "F6"),
    (egui::Key::F7, "F7"),
    (egui::Key::F8, "F8"),
    (egui::Key::F9, "F9"),
    (egui::Key::F10, "F10"),
    (egui::Key::F11, "F11"),
    (egui::Key::F12, "F12"),
];
