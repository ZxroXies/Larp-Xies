#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod icon;
mod install;
mod paths;
mod playtime;
mod saves;
mod theme;
mod update;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--check-paths") {
        let paths = paths::Paths::discover();
        let text = format!(
            "exe: {}\ntest: {}\nassets: {}\ndata: {}\nconfig: {}\nlauncher.ini: {}\n",
            paths.exe_dir.display(),
            paths.test_dir.display(),
            paths.assets_dir.display(),
            paths.data_dir.display(),
            paths.config_file.display(),
            paths.launcher_ini.display()
        );
        let _ = std::fs::write(paths.exe_dir.join("xeis-paths.txt"), text);
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([980.0, 640.0])
        .with_title("Xeis Port Launcher");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "Xeis Port Launcher",
        options,
        Box::new(|cc| Ok(Box::new(app::LauncherApp::new(cc)))),
    )
}

fn app_icon() -> Option<egui::IconData> {
    let paths = paths::Paths::discover();
    let image = image::open(paths.assets_dir.join("logos/symbol_logo.png")).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}
