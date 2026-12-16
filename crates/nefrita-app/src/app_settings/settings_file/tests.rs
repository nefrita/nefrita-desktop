use std::net::SocketAddr;

use serde_json::json;

use super::*;
use crate::app_settings::temporary_directory::TemporaryDirectory;
use crate::app_settings::{SettingsNetwork, TorSettings, settings_file_in};

const TOR_BROWSER_SOCKS_PROXY_ADDRESS: &str = "127.0.0.1:9150";

fn tor_browser_settings() -> AppSettings {
    AppSettings {
        tor: TorSettings {
            enabled: true,
            socks_proxy_address: SocketAddr::from(([127, 0, 0, 1], 9150)),
        },
        network: SettingsNetwork::Xbt,
    }
}

#[test]
fn a_missing_settings_file_gives_the_default_settings() {
    let temporary_directory = TemporaryDirectory::create();
    assert_eq!(
        read_settings_file(&temporary_directory.settings_file()),
        LoadedSettings::Usable(AppSettings::default())
    );
}

#[test]
fn a_directory_in_place_of_the_settings_file_is_unreadable() {
    let temporary_directory = TemporaryDirectory::create();
    let directory_in_place_of_the_file = temporary_directory.settings_file();
    fs::create_dir(&directory_in_place_of_the_file).expect("the directory should be created");
    assert_eq!(
        read_settings_file(&directory_in_place_of_the_file),
        LoadedSettings::Unreadable
    );
}

#[test]
fn settings_written_in_a_new_directory_read_back_the_same() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = settings_file_in(temporary_directory.path().join("new-directory"));
    write_settings_file(&settings_file, &tor_browser_settings())
        .expect("the settings file should be written");
    assert_eq!(
        read_settings_file(&settings_file),
        LoadedSettings::Usable(tor_browser_settings())
    );
}

#[test]
fn the_settings_file_is_json_with_tor_and_network() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = temporary_directory.settings_file();
    write_settings_file(&settings_file, &tor_browser_settings())
        .expect("the settings file should be written");
    let written_bytes = fs::read(&settings_file).expect("the settings file should be read");
    let written_json: serde_json::Value =
        serde_json::from_slice(&written_bytes).expect("the settings file should be JSON");
    assert_eq!(
        written_json,
        json!({
            "tor": {
                "enabled": true,
                "socks_proxy_address": TOR_BROWSER_SOCKS_PROXY_ADDRESS,
            },
            "network": "xbt",
        })
    );
}

#[test]
fn a_setting_that_the_app_does_not_know_is_ignored() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = temporary_directory.settings_file();
    let json_with_an_unknown_setting = json!({
        "tor": {
            "enabled": true,
            "socks_proxy_address": TOR_BROWSER_SOCKS_PROXY_ADDRESS,
        },
        "network": "xbt",
        "unit": "sats",
    });
    fs::write(&settings_file, json_with_an_unknown_setting.to_string())
        .expect("the settings file should be written");
    assert_eq!(
        read_settings_file(&settings_file),
        LoadedSettings::Usable(tor_browser_settings())
    );
}

#[test]
fn settings_files_that_do_not_give_settings_are_unreadable() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = temporary_directory.settings_file();
    let tor_settings_json = json!({
        "enabled": false,
        "socks_proxy_address": TOR_BROWSER_SOCKS_PROXY_ADDRESS,
    });
    let unreadable_file_contents_by_file_defect = [
        ("without tor", json!({"network": "xbt"}).to_string()),
        (
            "without network",
            json!({"tor": tor_settings_json}).to_string(),
        ),
        (
            "with a network that Settings does not offer",
            json!({"tor": tor_settings_json, "network": "xbt-regtest"}).to_string(),
        ),
        ("with broken JSON", "{\"tor\": ".to_owned()),
    ];
    for (file_defect, unreadable_file_contents) in unreadable_file_contents_by_file_defect {
        fs::write(&settings_file, unreadable_file_contents)
            .expect("the settings file should be written");
        assert_eq!(
            read_settings_file(&settings_file),
            LoadedSettings::Unreadable,
            "{file_defect}"
        );
    }
}

#[test]
fn writing_leaves_only_the_settings_file_in_its_directory() {
    let temporary_directory = TemporaryDirectory::create();
    let settings_file = temporary_directory.settings_file();
    write_settings_file(&settings_file, &tor_browser_settings())
        .expect("the settings file should be written");
    let directory_entry_count = fs::read_dir(temporary_directory.path())
        .expect("the directory should be listed")
        .count();
    assert_eq!(directory_entry_count, 1);
    assert!(settings_file.is_file());
}
