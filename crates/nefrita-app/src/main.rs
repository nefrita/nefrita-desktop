#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_settings;
mod board_ports;
mod device_connection;
mod device_unlock;
mod pin_server_choice;
mod wallet_creation;

use std::process::ExitCode;

use tauri::Manager;

fn main() -> ExitCode {
    match tauri::Builder::default()
        .manage(device_connection::ConnectedDeviceSlot::default())
        .setup(|app| {
            let configuration_directory = app.path().app_config_dir().ok();
            let settings_file = configuration_directory.map(app_settings::settings_file_in);
            app.manage(app_settings::SettingsSlot::load(settings_file));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_settings::read_settings,
            app_settings::save_settings,
            board_ports::search_board_ports,
            device_connection::connect_device,
            device_connection::disconnect_device,
            device_unlock::unlock_device,
            device_unlock::logout_device,
            pin_server_choice::set_custom_pin_server,
            pin_server_choice::reset_pin_server,
            wallet_creation::create_wallet,
        ])
        .run(tauri::generate_context!())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(startup_failure) => {
            eprintln!("Nefrita could not start: {startup_failure}");
            ExitCode::FAILURE
        }
    }
}
