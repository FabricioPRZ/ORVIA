mod platform;

use orvia_core::{Platform, Preferences, Theme};
use orvia_database::Database;
use platform::TauriPlatform;
use serde::Serialize;
use std::{error::Error, path::Path, sync::Mutex};
use tauri::{App, AppHandle, Manager, State};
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
    app.manage(Db(Mutex::new(db)));
    tracing::info!("ORVIA {} iniciada", app.package_info().version);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![app_info, get_preferences, set_theme])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}