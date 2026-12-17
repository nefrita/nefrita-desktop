use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::app_settings::{AppSettings, LoadedSettings};

const PARTIAL_FILE_SUFFIX: &str = ".partial";

pub(super) fn read_settings_file(settings_file: &Path) -> LoadedSettings {
    match fs::read(settings_file) {
        Ok(settings_file_contents) => serde_json::from_slice(&settings_file_contents)
            .map_or(LoadedSettings::Unreadable, LoadedSettings::Usable),
        Err(reading_failure) if reading_failure.kind() == io::ErrorKind::NotFound => {
            LoadedSettings::Usable(AppSettings::default())
        }
        Err(_) => LoadedSettings::Unreadable,
    }
}

pub(super) fn write_settings_file(
    settings_file: &Path,
    app_settings: &AppSettings,
) -> io::Result<()> {
    if let Some(settings_directory) = settings_file.parent() {
        fs::create_dir_all(settings_directory)?;
    }
    let settings_json = serde_json::to_vec_pretty(app_settings)?;
    let partial_file = with_partial_suffix(settings_file);
    let mut opened_partial_file = File::create(&partial_file)?;
    opened_partial_file.write_all(&settings_json)?;
    opened_partial_file.sync_all()?;
    fs::rename(&partial_file, settings_file)
}

fn with_partial_suffix(settings_file: &Path) -> PathBuf {
    let mut partial_file = settings_file.as_os_str().to_owned();
    partial_file.push(PARTIAL_FILE_SUFFIX);
    PathBuf::from(partial_file)
}

#[cfg(test)]
mod tests;
