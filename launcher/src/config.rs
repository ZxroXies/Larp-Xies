use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Default)]
pub struct IniDoc {
    pub lines: Vec<String>,
    pub values: BTreeMap<String, String>,
}

impl IniDoc {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let mut values = BTreeMap::new();
        for line in &lines {
            let t = line.trim_start();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim().to_lowercase();
                if !key.is_empty() {
                    values.insert(key, value.trim().to_owned());
                }
            }
        }
        Self { lines, values }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(&key.to_lowercase()).map(String::as_str)
    }

    pub fn get_or(&self, key: &str, default: &str) -> String {
        self.get(key).unwrap_or(default).to_owned()
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.values.insert(key.to_lowercase(), value.into());
    }

    pub fn keys(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    /// Reads the `Values:` comment above a key. Keys without an enumerated
    /// list, such as paths and ranges, keep the text field.
    pub fn options_for(&self, key: &str) -> Vec<String> {
        let wanted = key.trim().to_ascii_lowercase();
        let mut key_index = None;
        for (index, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with(';')
                || trimmed.starts_with('#')
                || trimmed.starts_with('[')
            {
                continue;
            }
            if let Some((candidate, _)) = line.split_once('=') {
                if candidate.trim().eq_ignore_ascii_case(&wanted) {
                    key_index = Some(index);
                    break;
                }
            }
        }
        let Some(key_index) = key_index else {
            return Vec::new();
        };
        for line in self.lines[..key_index].iter().rev() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !trimmed.starts_with(';') {
                break;
            }
            let body = trimmed.trim_start_matches(';').trim();
            let Some(rest) = body.strip_prefix("Values:") else {
                continue;
            };
            let raw = rest
                .split("Takes effect")
                .next()
                .unwrap_or(rest)
                .trim()
                .trim_end_matches('.')
                .trim();
            if raw.is_empty()
                || raw.contains("folder's path")
                || raw.contains("a folder")
                || raw.contains(" to ")
            {
                return Vec::new();
            }
            let mut options: Vec<String> = Vec::new();
            for item in raw.split(',') {
                let item = item.trim().trim_end_matches('.').trim();
                if item.is_empty() {
                    continue;
                }
                let item = if item.eq_ignore_ascii_case("default (off)") {
                    "default"
                } else {
                    item
                };
                if !options.iter().any(|value| value.eq_ignore_ascii_case(item)) {
                    options.push(item.to_owned());
                }
            }
            return if options.len() > 1 { options } else { Vec::new() };
        }
        Vec::new()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut written = BTreeSet::new();
        let mut out = String::new();
        for line in &self.lines {
            let t = line.trim_start();
            if !t.is_empty() && !t.starts_with(';') && !t.starts_with('#') && !t.starts_with('[') {
                if let Some((key, _)) = line.split_once('=') {
                    let lower = key.trim().to_lowercase();
                    if let Some(value) = self.values.get(&lower) {
                        out.push_str(key.trim_end());
                        out.push_str(" = ");
                        out.push_str(value);
                        out.push('\n');
                        written.insert(lower);
                        continue;
                    }
                }
            }
            out.push_str(line);
            out.push('\n');
        }
        for (key, value) in &self.values {
            if !written.contains(key) {
                out.push_str(key);
                out.push_str(" = ");
                out.push_str(value);
                out.push('\n');
            }
        }
        fs::write(path, out)
    }
}

pub fn find_data_dir(root: &Path) -> PathBuf {
    if root.join("settings.ini").is_file() {
        return root.to_path_buf();
    }
    let mut dirs: Vec<PathBuf> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("settings.ini").is_file())
        .collect();
    dirs.sort();
    dirs.into_iter().next().unwrap_or_else(|| root.to_path_buf())
}

pub fn first_line(path: &Path) -> String {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.lines().next().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::IniDoc;

    fn doc() -> IniDoc {
        IniDoc {
            lines: vec![
                "; Values: default, off, on. Takes effect at once.".to_owned(),
                "flag = on".to_owned(),
                "; Values: default, 0 to 30. Takes effect at once.".to_owned(),
                "range = default".to_owned(),
                "; Values: default, a folder's path. Takes effect next start.".to_owned(),
                "path = default".to_owned(),
                "; Values: default (off), off, on. Takes effect next start.".to_owned(),
                "keep = default".to_owned(),
            ],
            values: Default::default(),
        }
    }

    #[test]
    fn reads_enumerated_values() {
        assert_eq!(doc().options_for("flag"), vec!["default", "off", "on"]);
        assert_eq!(doc().options_for("keep"), vec!["default", "off", "on"]);
    }

    #[test]
    fn leaves_ranges_and_paths_as_text() {
        assert!(doc().options_for("range").is_empty());
        assert!(doc().options_for("path").is_empty());
        assert!(doc().options_for("missing").is_empty());
    }
}
