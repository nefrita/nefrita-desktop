use std::fs;
use std::net::Ipv6Addr;

use serde_json::json;

use super::*;
use crate::app_settings::temporary_directory::TemporaryDirectory;

const TOR_BROWSER_SOCKS_PROXY_ADDRESS: &str = "127.0.0.1:9150";

fn tor_browser_details() -> SettingsDetails {
    SettingsDetails {
        tor_enabled: true,
        tor_socks_proxy_address: TOR_BROWSER_SOCKS_PROXY_ADDRESS.to_owned(),
        network: SettingsNetwork::Xbt,
    }
}

fn tor_browser_settings() -> AppSettings {
    checked_app_settings(tor_browser_details()).expect("the details should be valid")
}

fn tor_browser_reading() -> SettingsReading {
    SettingsReading {
        settings_details: tor_browser_details(),
        unreadable_file: false,
    }
}

fn checked_tor_socks_proxy_address(typed_address: &str) -> Result<SocketAddr, SettingsError> {
    let settings_details = SettingsDetails {
        tor_socks_proxy_address: typed_address.to_owned(),
        ..tor_browser_details()
    };
    let app_settings = checked_app_settings(settings_details)?;
    Ok(app_settings.tor.socks_proxy_address)
}

#[test]
fn default_settings_have_tor_off_at_the_tor_service_port_and_the_network_of_the_build() {
    assert_eq!(
        AppSettings::default(),
        AppSettings {
            tor: TorSettings {
                enabled: false,
                socks_proxy_address: SocketAddr::from(([127, 0, 0, 1], 9050)),
            },
            network: SettingsNetwork::default_for_build(cfg!(debug_assertions)),
        }
    );
}

#[test]
fn development_builds_default_to_xbt_testnet4_and_release_builds_to_xbt() {
    assert_eq!(
        SettingsNetwork::default_for_build(true),
        SettingsNetwork::XbtTestnet4
    );
    assert_eq!(
        SettingsNetwork::default_for_build(false),
        SettingsNetwork::Xbt
    );
}

#[test]
fn settings_networks_become_their_device_networks() {
    assert_eq!(Network::from(SettingsNetwork::Xbt), Network::Xbt);
    assert_eq!(
        Network::from(SettingsNetwork::XbtTestnet4),
        Network::XbtTestnet4
    );
}

#[test]
fn settings_details_become_the_settings_to_save() {
    assert_eq!(
        checked_app_settings(tor_browser_details()),
        Ok(AppSettings {
            tor: TorSettings {
                enabled: true,
                socks_proxy_address: SocketAddr::from(([127, 0, 0, 1], 9150)),
            },
            network: SettingsNetwork::Xbt,
        })
    );
}

#[test]
fn addresses_with_an_ip_and_a_port_are_accepted_for_the_tor_socks_proxy() {
    assert_eq!(
        checked_tor_socks_proxy_address("127.0.0.1:9150"),
        Ok(SocketAddr::from(([127, 0, 0, 1], 9150)))
    );
    assert_eq!(
        checked_tor_socks_proxy_address("[::1]:9050"),
        Ok(SocketAddr::from((Ipv6Addr::LOCALHOST, 9050)))
    );
}

#[test]
fn addresses_without_an_ip_and_a_port_are_refused_for_the_tor_socks_proxy() {
    for refused_address in ["localhost:9050", "127.0.0.1", ""] {
        assert_eq!(
            checked_tor_socks_proxy_address(refused_address),
            Err(SettingsError::InvalidTorSocksProxyAddress),
            "{refused_address:?}"
        );
    }
}

#[test]
fn saved_settings_are_read_back_now_and_after_loading_them_again() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = temporary_directory.settings_file();
    let settings_slot = SettingsSlot::load(Some(settings_file.clone()));
    assert_eq!(settings_slot.save(tor_browser_settings()), Ok(()));
    assert_eq!(settings_slot.reading(), tor_browser_reading());
    assert_eq!(
        SettingsSlot::load(Some(settings_file)).reading(),
        tor_browser_reading()
    );
}

#[test]
fn saving_fixes_an_unreadable_settings_file() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = temporary_directory.settings_file();
    fs::write(&settings_file, "{\"tor\": ").expect("the unreadable file should be written");
    let settings_slot = SettingsSlot::load(Some(settings_file.clone()));
    assert_eq!(
        settings_slot.reading(),
        SettingsReading {
            settings_details: SettingsDetails::from(AppSettings::default()),
            unreadable_file: true,
        }
    );
    assert_eq!(settings_slot.save(tor_browser_settings()), Ok(()));
    assert_eq!(settings_slot.reading(), tor_browser_reading());
    assert_eq!(
        SettingsSlot::load(Some(settings_file)).reading(),
        tor_browser_reading()
    );
}

#[test]
fn settings_stay_as_they_were_when_the_settings_file_cannot_be_written() {
    let temporary_directory = TemporaryDirectory::create();
    let file_in_place_of_the_directory = temporary_directory.path().join("settings-directory");
    fs::write(&file_in_place_of_the_directory, "")
        .expect("the file in place of the directory should be written");
    for settings_before_the_failed_save in [
        LoadedSettings::Usable(AppSettings::default()),
        LoadedSettings::Unreadable,
    ] {
        let settings_slot = SettingsSlot {
            settings_file: Some(settings_file_in(file_in_place_of_the_directory.clone())),
            loaded_settings: Mutex::new(settings_before_the_failed_save),
        };
        assert_eq!(
            settings_slot.save(tor_browser_settings()),
            Err(SettingsError::SettingsNotSaved)
        );
        assert_eq!(
            *settings_slot.lock_loaded_settings(),
            settings_before_the_failed_save
        );
    }
}

#[test]
fn without_a_configuration_directory_the_default_settings_are_used_and_saving_fails() {
    let settings_slot = SettingsSlot::load(None);
    assert_eq!(
        settings_slot.reading(),
        SettingsReading {
            settings_details: SettingsDetails::from(AppSettings::default()),
            unreadable_file: false,
        }
    );
    assert_eq!(
        settings_slot.save(tor_browser_settings()),
        Err(SettingsError::SettingsNotSaved)
    );
}

#[test]
fn the_slot_gives_its_settings_only_when_they_are_usable() {
    let usable_settings_by_loaded_settings = [
        (
            LoadedSettings::Usable(tor_browser_settings()),
            Some(tor_browser_settings()),
        ),
        (LoadedSettings::Unreadable, None),
    ];
    for (loaded_settings, expected_usable_settings) in usable_settings_by_loaded_settings {
        let settings_slot = SettingsSlot {
            settings_file: None,
            loaded_settings: Mutex::new(loaded_settings),
        };
        assert_eq!(
            settings_slot.usable_settings(),
            expected_usable_settings,
            "{loaded_settings:?}"
        );
    }
}

#[test]
fn settings_details_use_the_field_names_that_typescript_sends_and_reads() {
    let details_json = json!({
        "torEnabled": true,
        "torSocksProxyAddress": TOR_BROWSER_SOCKS_PROXY_ADDRESS,
        "network": "xbt",
    });
    assert_eq!(
        serde_json::from_value::<SettingsDetails>(details_json.clone())
            .expect("the sent details should deserialize"),
        tor_browser_details()
    );
    assert_eq!(
        serde_json::to_value(tor_browser_details()).expect("the details should serialize"),
        details_json
    );
}

#[test]
fn settings_reading_uses_the_field_names_that_typescript_reads() {
    let settings_reading = SettingsReading {
        settings_details: tor_browser_details(),
        unreadable_file: true,
    };
    assert_eq!(
        serde_json::to_value(settings_reading).expect("the reading should serialize"),
        json!({
            "settingsDetails": {
                "torEnabled": true,
                "torSocksProxyAddress": TOR_BROWSER_SOCKS_PROXY_ADDRESS,
                "network": "xbt",
            },
            "unreadableFile": true,
        })
    );
}

#[test]
fn settings_networks_use_the_names_that_typescript_sends_and_reads() {
    let names_by_settings_network = [
        (SettingsNetwork::Xbt, "xbt"),
        (SettingsNetwork::XbtTestnet4, "xbt-testnet4"),
    ];
    for (settings_network, expected_name) in names_by_settings_network {
        assert_eq!(
            serde_json::to_value(settings_network).expect("the network should serialize"),
            json!(expected_name)
        );
        assert_eq!(
            serde_json::from_value::<SettingsNetwork>(json!(expected_name))
                .expect("the network name should deserialize"),
            settings_network
        );
    }
}

#[test]
fn settings_errors_serialize_as_their_codes() {
    let codes_by_settings_error = [
        (
            SettingsError::InvalidTorSocksProxyAddress,
            "invalid-tor-socks-proxy-address",
        ),
        (SettingsError::SettingsNotSaved, "settings-not-saved"),
        (SettingsError::CommandInterrupted, "command-interrupted"),
    ];
    for (settings_error, expected_code) in codes_by_settings_error {
        assert_eq!(
            serde_json::to_value(settings_error).expect("a settings error should serialize"),
            json!(expected_code)
        );
    }
}
