//! Lo que ORVIA hace en el equipo: abrir apps y navegador, y gestionar el Wi-Fi.
pub mod browser;
pub mod native;
pub mod network;
mod process;
pub mod programs;
pub mod update;

pub use process::Running;
