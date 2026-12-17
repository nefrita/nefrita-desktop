import { invoke } from "@tauri-apps/api/core";
import type { SettingsDetails } from "../bindings/SettingsDetails";
import type { SettingsReading } from "../bindings/SettingsReading";

export function readSettings(): Promise<SettingsReading> {
  return invoke<SettingsReading>("read_settings");
}

export function saveSettings(settingsDetails: SettingsDetails): Promise<void> {
  return invoke<void>("save_settings", { settingsDetails });
}
