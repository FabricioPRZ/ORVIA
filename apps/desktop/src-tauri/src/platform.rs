use orvia_core::Platform;
use std::{io, path::PathBuf};
use tauri::{AppHandle, Manager};

pub struct TauriPlatform(pub AppHandle);

impl Platform for TauriPlatform {
    fn data_dir(&self) -> io::Result<PathBuf> {
        self.0.path().app_data_dir().map_err(io::Error::other)
    }
    fn log_dir(&self) -> io::Result<PathBuf> {
        self.0.path().app_log_dir().map_err(io::Error::other)
    }
}