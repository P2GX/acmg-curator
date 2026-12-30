//! The location of the curation file last used, in ~/.acmg-curator/settings.json.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// An empty string means that nothing has been chosen
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub curation: String,
}

/// The defaults if there is no settings file yet
pub fn read(file: &Path) -> Result<Settings, String> {
    let content = match fs::read_to_string(file) {
        Ok(content) => content,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(format!("Could not read {}: {e}", file.display())),
    };
    serde_json::from_str(&content)
        .map_err(|e| format!("{} is not a settings file: {e}", file.display()))
}

pub fn write(file: &Path, settings: &Settings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let temporary = file.with_extension("json.tmp");
    file.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&temporary, json))
        .and_then(|()| fs::rename(&temporary, file))
        .map_err(|e| format!("Could not save {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_what_was_saved() {
        let folder = std::env::temp_dir().join(format!("acmg-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let file = folder.join("new").join("settings.json");
        assert_eq!(read(&file).unwrap(), Settings::default());

        let settings = Settings { curation: "/somewhere/curation.json".into() };
        write(&file, &settings).unwrap();
        assert_eq!(read(&file).unwrap(), settings);

        fs::write(&file, "not JSON").unwrap();
        assert!(read(&file).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
