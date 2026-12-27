//! Actualización desde Ajustes. Solo donde apt gestiona ORVIA; en el resto se abre la descarga.
use crate::process::command;
use std::{io, path::Path};

const DOWNLOAD: &str = "https://github.com/FabricioPRZ/ORVIA/releases/latest";
const UNIT: &str = "orvia-update.service";

/// ORVIA se instaló con `install.sh` y su paquete trae el servicio.
pub fn managed() -> bool {
    cfg!(target_os = "linux")
        && Path::new("/etc/apt/sources.list.d/orvia.list").exists()
        && Path::new("/usr/lib/systemd/system").join(UNIT).exists()
}

/// Instala la versión nueva; vuelve al terminar. El programa abierto sigue siendo el anterior.
pub fn install() -> io::Result<()> {
    let status = command("systemctl").args(["start", UNIT]).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("{UNIT}: {status}"))) }
}

/// Abre la página de descarga en el navegador del usuario.
pub fn open_download() -> io::Result<()> {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("explorer.exe", &[DOWNLOAD])
    } else if cfg!(target_os = "macos") {
        ("/usr/bin/open", &[DOWNLOAD])
    } else {
        ("xdg-open", &[DOWNLOAD])
    };
    command(program).args(args).spawn().map(drop)
}

/// El equipo se configuró con `orvia-tv on`: entra solo y no pide contraseñas.
pub fn tv_mode() -> bool {
    cfg!(target_os = "linux") && Path::new("/etc/orvia/tv").exists()
}
