use crate::config::{find_data_dir, IniDoc};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Paths {
    pub exe_dir: PathBuf,
    pub test_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub data_dir: PathBuf,
    pub config_file: PathBuf,
    pub launcher_ini: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        let exe_dir = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
        let config_file = exe_dir.join("xeis.ini");
        let cfg = IniDoc::load(&config_file);

        let test_dir = cfg
            .get("test_dir")
            .map(PathBuf::from)
            .filter(|p| p.join("bin/launch.ps1").is_file())
            .or_else(|| {
                find_up(&exe_dir, |a| {
                    a.join("target/test-series-s/bin/launch.ps1").is_file()
                })
                .map(|a| a.join("target/test-series-s"))
            })
            .or_else(|| {
                find_up(&exe_dir, |a| {
                    a.join("bin/launch.ps1").is_file() && a.join("series-s.cmd").is_file()
                })
            })
            .unwrap_or_default();

        let assets_dir = cfg
            .get("assets_dir")
            .map(PathBuf::from)
            .filter(|p| p.join("logos").is_dir() && p.join("backgrounds").is_dir())
            .or_else(|| {
                find_up(&exe_dir, |a| {
                    a.join("logos").is_dir() && a.join("backgrounds").is_dir()
                })
            })
            .unwrap_or_default();

        let portable = test_dir.join("PORTABLE.txt").is_file();
        let data_dir = cfg
            .get("data_dir")
            .map(PathBuf::from)
            .filter(|p| p.join("settings.ini").is_file())
            .or_else(|| {
                let root = if portable {
                    test_dir.join("data")
                } else {
                    let local = std::env::var_os("LOCALAPPDATA")?;
                    PathBuf::from(local).join("larp/nuxi-test/data")
                };
                let found = find_data_dir(&root);
                found.join("settings.ini").is_file().then_some(found)
            })
            .unwrap_or_default();

        Self {
            launcher_ini: test_dir.join("launcher.ini"),
            test_dir,
            assets_dir,
            data_dir,
            config_file,
            exe_dir,
        }
    }

    pub fn settings(&self) -> PathBuf {
        self.data_dir.join("settings.ini")
    }

    pub fn menu_style(&self) -> PathBuf {
        self.data_dir.join("menu_style.ini")
    }

    pub fn options(&self) -> PathBuf {
        self.test_dir.join("options.ini")
    }

    pub fn controls(&self) -> PathBuf {
        self.test_dir.join("controls.ini")
    }

    pub fn saves_dir(&self) -> PathBuf {
        self.data_dir.join("saves")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.assets_dir.join("thumbs")
    }

    pub fn mfg_json(&self) -> PathBuf {
        self.test_dir.join("RTXMFG-Universal.json")
    }

    pub fn mfg_ui(&self) -> PathBuf {
        self.test_dir.join("RTXMFG-UI.ini")
    }

    pub fn launch_script(&self) -> PathBuf {
        self.test_dir.join("bin/launch.ps1")
    }

    pub fn mfg_dll(&self) -> PathBuf {
        self.test_dir.join("bin/mfg-unlocker/MFGUnlocker.dll")
    }

    pub fn mfg_ready(&self) -> bool {
        self.mfg_dll().is_file()
    }

    pub fn streamline_dir(&self, configured: &str) -> PathBuf {
        let configured = configured.trim();
        if configured.is_empty() || configured.eq_ignore_ascii_case("default") {
            return self.test_dir.join("bin/streamline");
        }
        let path = PathBuf::from(configured);
        if path.is_absolute() {
            path
        } else {
            self.test_dir.join(path)
        }
    }

    pub fn game_dir(&self) -> String {
        std::fs::read_to_string(self.test_dir.join("game-dir.txt"))
            .ok()
            .and_then(|s| s.lines().next().map(clean_game_dir))
            .unwrap_or_default()
    }

    pub fn game_ready(&self) -> bool {
        let dir = self.game_dir();
        !dir.is_empty() && Path::new(&dir).join("game_scarlett_master.exe").is_file()
    }

    pub fn set_game_dir(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::write(
            self.test_dir.join("game-dir.txt"),
            format!("{}\n", clean_game_dir(&dir.display().to_string())),
        )
    }

    pub fn build_line(&self) -> String {
        crate::config::first_line(&self.test_dir.join("BUILD.txt"))
    }
}

fn find_up(start: &Path, test: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    start.ancestors().find(|a| test(a)).map(Path::to_path_buf)
}

/// `canonicalize()` adds a Windows verbatim prefix (`\\?\`). Windows
/// PowerShell and `Join-Path` cannot use it as a drive path, so store the
/// plain path in `game-dir.txt`.
fn clean_game_dir(value: &str) -> String {
    let value = value.trim_start_matches('\u{feff}').trim().trim_matches('"');
    let value = if let Some(rest) = value.strip_prefix(r"\\?\UNC\") {
        format!("\\\\{rest}")
    } else {
        value.to_owned()
    };
    value
        .strip_prefix(r"\\?\")
        .unwrap_or(&value)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::clean_game_dir;

    #[test]
    fn stores_a_plain_windows_drive_path() {
        assert_eq!(clean_game_dir(r"\\?\E:\Game\GTA_VI"), r"E:\Game\GTA_VI");
        assert_eq!(clean_game_dir("E:\\Game\\GTA_VI\r\n"), r"E:\Game\GTA_VI");
        assert_eq!(clean_game_dir("\"E:\\Game\\GTA_VI\""), r"E:\Game\GTA_VI");
    }

    #[test]
    fn keeps_a_plain_unc_path() {
        assert_eq!(
            clean_game_dir(r"\\?\UNC\server\share\game"),
            r"\\server\share\game"
        );
    }
}
