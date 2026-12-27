//! Apagar el equipo.
use crate::process::command;
use std::io;

/// Apaga el equipo. En Linux no pide contraseña si la sesión está abierta en la propia pantalla.
pub fn off() -> io::Result<()> {
    #[cfg(target_os = "linux")]
    let mut order = command("systemctl");
    #[cfg(target_os = "linux")]
    order.args(["poweroff", "--no-ask-password"]);
    #[cfg(windows)]
    let mut order = command("shutdown");
    #[cfg(windows)]
    order.args(["/s", "/t", "0"]);
    #[cfg(target_os = "macos")]
    let mut order = command("/usr/bin/osascript");
    #[cfg(target_os = "macos")]
    order.args(["-e", "tell application \"System Events\" to shut down"]);
    let status = order.status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("terminó con {status}"))) }
}
