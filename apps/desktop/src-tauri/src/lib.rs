mod platform;
mod remote;
mod tv;

use orvia_core::{Platform, Preferences, Theme};
use orvia_database::Database;
use platform::TauriPlatform;
use serde::Serialize;
use std::{error::Error, path::Path};
use tauri::{App, AppHandle, Manager, RunEvent, State, WebviewWindow};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tv::{SharedTv, TvState};

type Tv<'a> = State<'a, SharedTv>;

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
fn get_preferences(tv: Tv) -> Result<Preferences, String> {
    tv.db.lock().map_err(report)?.preferences().map_err(report)
}

#[tauri::command]
fn set_theme(tv: Tv, theme: Theme) -> Result<(), String> {
    tv.db.lock()
        .map_err(report)?
        .save_preferences(&Preferences { theme })
        .map_err(report)
}

#[tauri::command]
fn get_fullscreen(tv: Tv) -> Result<bool, String> {
    tv.db.lock().map_err(report)?.fullscreen().map_err(report)
}

#[tauri::command]
fn toggle_fullscreen(window: WebviewWindow, tv: Tv) -> Result<bool, String> {
    let next = !window.is_fullscreen().map_err(report)?;
    window.set_fullscreen(next).map_err(report)?;
    tv.db.lock().map_err(report)?.set_fullscreen(next).map_err(report)?;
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
    if (db.fullscreen()? || orvia_system::update::tv_mode())
        && let Some(window) = app.get_webview_window("main") {
            window.set_fullscreen(true)?;
        }
    let tv = TvState::new(app.handle().clone(), platform.data_dir()?, db);
    app.manage(tv.clone());
    tv.clone().watch_app();
    tv.clone().warm_up();
    let handle = app.handle().clone();
    tv.watch_network(move || handle.state::<remote::Remote>().in_use());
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
            remote::remote_info,
            tv::tv_state,
            tv::launch,
            tv::media,
            tv::shown,
            tv::end_show,
            tv::clear_recents,
            tv::use_profile,
            tv::news,
            tv::games,
            tv::photos,
            tv::photo,
            tv::wallpaper,
            tv::set_block_ads,
            tv::can_update,
            tv::install_update,
            tv::open_download
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let tv = app.state::<SharedTv>();
                tv.close_all();
                if tv.network.hotspot().is_some() {
                    tv.network.forget_hotspot();
                }
            }
        });
}
