//! Lo que ORVIA hace en el equipo: abrir apps y navegador, y gestionar el Wi-Fi.
pub mod feeds;
pub mod browser;
#[cfg(windows)]
mod desk;
pub mod native;
pub mod network;
mod process;
pub mod programs;
mod resident;
pub mod update;
#[cfg(target_os = "linux")]
mod player;
#[cfg(target_os = "linux")]
mod windows;

pub use process::Running;
