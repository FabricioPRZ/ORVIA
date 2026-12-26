//! Lo que ORVIA hace en el equipo: abrir apps y navegador, y gestionar el Wi-Fi.
pub mod browser;
pub mod network;
mod process;
pub mod programs;

pub use process::Running;
