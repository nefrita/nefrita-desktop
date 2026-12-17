mod network_choice;
mod pin_server_route;
mod settings_file;
#[cfg(test)]
mod temporary_directory;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use nefrita_device::Network;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub(crate) use network_choice::{fixed_network, unlock_network};
pub(crate) use pin_server_route::pin_server_for;
use settings_file::{read_settings_file, write_settings_file};

const SETTINGS_FILE_NAME: &str = "settings.json";
const TOR_SERVICE_PORT: u16 = 9050;
const DEFAULT_TOR_SOCKS_PROXY_ADDRESS: SocketAddr =
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), TOR_SERVICE_PORT);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AppSettings {
    tor: TorSettings,
    network: SettingsNetwork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct TorSettings {
    enabled: bool,
    socks_proxy_address: SocketAddr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum SettingsNetwork {
    Xbt,
    XbtTestnet4,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SettingsDetails {
    tor_enabled: bool,
    tor_socks_proxy_address: String,
    network: SettingsNetwork,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SettingsReading {
    settings_details: SettingsDetails,
    unreadable_file: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum SettingsError {
    InvalidTorSocksProxyAddress,
    SettingsNotSaved,
    CommandInterrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoadedSettings {
    Usable(AppSettings),
    Unreadable,
}

pub struct SettingsSlot {
    settings_file: Option<PathBuf>,
    loaded_settings: Mutex<LoadedSettings>,
}

#[tauri::command]
pub async fn read_settings(app_handle: AppHandle) -> Result<SettingsReading, SettingsError> {
    tauri::async_runtime::spawn_blocking(move || app_handle.state::<SettingsSlot>().reading())
        .await
        .map_err(|_| SettingsError::CommandInterrupted)
}

#[tauri::command]
pub async fn save_settings(
    app_handle: AppHandle,
    settings_details: SettingsDetails,
) -> Result<(), SettingsError> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_settings = checked_app_settings(settings_details)?;
        app_handle.state::<SettingsSlot>().save(app_settings)
    })
    .await
    .map_err(|_| SettingsError::CommandInterrupted)?
}

pub fn settings_file_in(configuration_directory: PathBuf) -> PathBuf {
    configuration_directory.join(SETTINGS_FILE_NAME)
}

impl SettingsSlot {
    pub fn load(settings_file: Option<PathBuf>) -> Self {
        let loaded_settings = match &settings_file {
            Some(settings_file) => read_settings_file(settings_file),
            None => LoadedSettings::Usable(AppSettings::default()),
        };
        Self {
            settings_file,
            loaded_settings: Mutex::new(loaded_settings),
        }
    }

    pub fn usable_settings(&self) -> Option<AppSettings> {
        match *self.lock_loaded_settings() {
            LoadedSettings::Usable(app_settings) => Some(app_settings),
            LoadedSettings::Unreadable => None,
        }
    }

    fn reading(&self) -> SettingsReading {
        match *self.lock_loaded_settings() {
            LoadedSettings::Usable(app_settings) => SettingsReading {
                settings_details: SettingsDetails::from(app_settings),
                unreadable_file: false,
            },
            LoadedSettings::Unreadable => SettingsReading {
                settings_details: SettingsDetails::from(AppSettings::default()),
                unreadable_file: true,
            },
        }
    }

    fn save(&self, app_settings: AppSettings) -> Result<(), SettingsError> {
        let Some(settings_file) = &self.settings_file else {
            return Err(SettingsError::SettingsNotSaved);
        };
        let mut loaded_settings = self.lock_loaded_settings();
        write_settings_file(settings_file, &app_settings)
            .map_err(|_| SettingsError::SettingsNotSaved)?;
        *loaded_settings = LoadedSettings::Usable(app_settings);
        Ok(())
    }

    fn lock_loaded_settings(&self) -> MutexGuard<'_, LoadedSettings> {
        self.loaded_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl AppSettings {
    pub fn network(&self) -> SettingsNetwork {
        self.network
    }

    pub fn tor_enabled(&self) -> bool {
        self.tor.enabled
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            tor: TorSettings {
                enabled: false,
                socks_proxy_address: DEFAULT_TOR_SOCKS_PROXY_ADDRESS,
            },
            network: SettingsNetwork::default_for_build(cfg!(debug_assertions)),
        }
    }
}

impl SettingsNetwork {
    fn default_for_build(debug_build: bool) -> Self {
        if debug_build {
            Self::XbtTestnet4
        } else {
            Self::Xbt
        }
    }
}

impl From<SettingsNetwork> for Network {
    fn from(settings_network: SettingsNetwork) -> Self {
        match settings_network {
            SettingsNetwork::Xbt => Self::Xbt,
            SettingsNetwork::XbtTestnet4 => Self::XbtTestnet4,
        }
    }
}

impl From<AppSettings> for SettingsDetails {
    fn from(app_settings: AppSettings) -> Self {
        Self {
            tor_enabled: app_settings.tor.enabled,
            tor_socks_proxy_address: app_settings.tor.socks_proxy_address.to_string(),
            network: app_settings.network,
        }
    }
}

fn checked_app_settings(settings_details: SettingsDetails) -> Result<AppSettings, SettingsError> {
    let socks_proxy_address: SocketAddr = settings_details
        .tor_socks_proxy_address
        .parse()
        .map_err(|_| SettingsError::InvalidTorSocksProxyAddress)?;
    Ok(AppSettings {
        tor: TorSettings {
            enabled: settings_details.tor_enabled,
            socks_proxy_address,
        },
        network: settings_details.network,
    })
}

#[cfg(test)]
mod tests;
