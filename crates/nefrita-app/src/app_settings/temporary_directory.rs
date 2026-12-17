use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::app_settings::settings_file_in;

static CREATED_DIRECTORY_COUNT: AtomicUsize = AtomicUsize::new(0);

pub(super) struct TemporaryDirectory {
    directory_path: PathBuf,
}

impl TemporaryDirectory {
    pub(super) fn create() -> Self {
        let process_id = process::id();
        let directory_number = CREATED_DIRECTORY_COUNT.fetch_add(1, Ordering::Relaxed);
        let directory_name = format!("nefrita-settings-{process_id}-{directory_number}");
        let directory_path = env::temp_dir().join(directory_name);
        fs::create_dir_all(&directory_path).expect("the temporary directory should be created");
        Self { directory_path }
    }

    pub(super) fn path(&self) -> &Path {
        &self.directory_path
    }

    pub(super) fn settings_file(&self) -> PathBuf {
        settings_file_in(self.directory_path.clone())
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory_path);
    }
}
