mod platform;
mod remote;

use orvia_core::{Platform, Preferences, Theme};
use orvia_database::Database;
use platform::TauriPlatform;
use serde::Serialize;
use std::{error::Error, path::Path, sync::Mutex};
use tauri::{App, AppHandle, Manager, State, WebviewWindow};
use tracing_appender::rolling::{RollingFileAppender, Rotation};

struct Db(Mutex<Database>);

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

fn report(e: impl std::fmt::Display) -> String {
    tracing::error!("{e}");
    e.to_string()
}

#[tauri::command]
fn get_preferences(db: State<Db>) -> Result<Preferences, String> {
    db.0.lock().map_err(report)?.preferences().map_err(report)
}

#[tauri::command]
fn set_theme(db: State<Db>, theme: Theme) -> Result<(), String> {
    db.0.lock()
        .map_err(report)?
        .save_preferences(&Preferences { theme })
        .map_err(report)
}

#[tauri::command]
fn get_fullscreen(db: State<Db>) -> Result<bool, String> {
    db.0.lock().map_err(report)?.fullscreen().map_err(report)
}

#[tauri::command]
fn toggle_fullscreen(window: WebviewWindow, db: State<Db>) -> Result<bool, String> {
    let next = !window.is_fullscreen().map_err(report)?;
    window.set_fullscreen(next).map_err(report)?;
    db.0.lock().map_err(report)?.set_fullscreen(next).map_err(report)?;
    Ok(next)
}

fn init_logging(app: &App, dir: &Path) -> Result<(), Box<dyn Error>> {
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("orvia")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir)?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .init();
    // El guard debe vivir lo mismo que la app para no perder logs
    app.manage(guard);
    Ok(())
}

fn setup(app: &mut App) -> Result<(), Box<dyn Error>> {
    let platform = TauriPlatform(app.handle().clone());
    init_logging(app, &platform.log_dir()?)?;
    let (db, recovered) =
        Database::open_in(&platform).inspect_err(|e| tracing::error!("{e}"))?;
    if recovered {
        tracing::warn!("base de datos dañada: apartada y recuperada");
    }
    if db.fullscreen()? {
        if let Some(window) = app.get_webview_window("main") {
            window.set_fullscreen(true)?;
        }
    }
    app.manage(Db(Mutex::new(db)));
    tracing::info!("ORVIA {} iniciada", app.package_info().version);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(remote::Remote::default())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_preferences,
            set_theme,
            get_fullscreen,
            toggle_fullscreen,
            remote::remote_status,
            remote::toggle_remote,
            remote::decide_pairing,
            remote::new_pairing_code
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}