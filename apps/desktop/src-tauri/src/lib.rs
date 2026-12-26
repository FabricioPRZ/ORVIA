mod preferences;

use preferences::{Preferences, Theme};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
struct AppInfo {
    name: String,
    version: String,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let info = app.package_info();
    AppInfo {
        name: info.name.clone(),
        version: info.version.to_string(),
    }
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_preferences(app: AppHandle) -> Result<Preferences, String> {
    preferences::load(&data_dir(&app)?).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_theme(app: AppHandle, theme: Theme) -> Result<(), String> {
    preferences::save(&data_dir(&app)?, &Preferences { theme }).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info, get_preferences, set_theme])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}