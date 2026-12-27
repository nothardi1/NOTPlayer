use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub title: String,
    pub url: String,
}

/// Everything the user can change. Missing fields fall back to the defaults,
/// so a file from an older version keeps working.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub search: String,
    pub shield: bool,
    pub paused_hosts: Vec<String>,

    /// `gemini`, `compatible` or `offline`.
    pub engine: String,
    pub gemini_key: String,
    pub gemini_model: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub offline_backup: bool,
    /// Translate as soon as English subtitles are found on a page.
    pub auto_translate: bool,
    pub open_subs_key: String,

    pub sub_size: f64,
    pub sub_position: f64,

    pub bookmarks: Vec<Site>,
    pub recent: Vec<Site>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            search: "google".into(),
            shield: true,
            paused_hosts: vec![],
            engine: "gemini".into(),
            gemini_key: String::new(),
            gemini_model: String::new(),
            base_url: String::new(),
            api_key: String::new(),
            model: String::new(),
            offline_backup: true,
            auto_translate: true,
            open_subs_key: String::new(),
            sub_size: 1.0,
            sub_position: 8.0,
            bookmarks: vec![],
            recent: vec![],
        }
    }
}

impl Settings {
    pub fn load(file: &Path) -> Self {
        read(file).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        write(file, self)
    }
}

pub fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

/// Writes to a temporary file first, so a crash cannot leave half a file.
pub fn write(file: &Path, what: &impl Serialize) -> Result<(), String> {
    let dir = file.parent().ok_or("no settings folder")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("tmp");
    let json = serde_json::to_vec_pretty(what).map_err(|e| e.to_string())?;
    fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, file)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_old_files_and_survives_broken_ones() {
        let dir = std::env::temp_dir().join(format!("np-set-{}", std::process::id()));
        let file = dir.join("settings.json");
        let s = Settings { sub_size: 1.4, ..Default::default() };
        s.save(&file).unwrap();
        assert_eq!(Settings::load(&file).sub_size, 1.4);
        fs::write(&file, r#"{"theme":"light"}"#).unwrap();
        let old = Settings::load(&file);
        assert!(old.theme == "light" && old.shield);
        fs::write(&file, "{").unwrap();
        assert_eq!(Settings::load(&file).theme, "dark");
        let _ = fs::remove_dir_all(dir);
    }
}
