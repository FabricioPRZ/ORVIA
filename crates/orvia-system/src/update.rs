//! Actualización desde Ajustes: con apt en Linux y con el propio instalador en Windows. En el resto
//! se abre la descarga.
use crate::process::command;
use std::{io, path::Path};

const DOWNLOAD: &str = "https://github.com/FabricioPRZ/ORVIA/releases/latest";
const UNIT: &str = "orvia-update.service";

/// Con qué se instaló ORVIA. En Windows se actualiza con lo mismo: mezclarlos dejaría dos copias.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Package {
    /// El `.exe`: no necesita permiso de administrador.
    Setup,
    /// El `.msi`: Windows pide confirmar con un «Sí».
    Msi,
    Other,
}

/// ORVIA puede instalar sola la versión nueva.
pub fn managed(package: Package) -> bool {
    if cfg!(windows) {
        return package != Package::Other;
    }
    cfg!(target_os = "linux")
        && Path::new("/etc/apt/sources.list.d/orvia.list").exists()
        && Path::new("/usr/lib/systemd/system").join(UNIT).exists()
}

/// Instala la versión nueva con apt; vuelve al terminar. El programa abierto sigue siendo el anterior.
#[cfg(not(windows))]
pub fn install() -> io::Result<()> {
    let status = command("systemctl").args(["start", UNIT]).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("{UNIT}: {status}"))) }
}

#[cfg(windows)]
pub use installer::{Installer, download};

#[cfg(windows)]
mod installer {
    use super::{Package, command};
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{
        fs, io,
        os::windows::process::CommandExt,
        path::{Path, PathBuf},
        process::Stdio,
    };

    const LATEST: &str = "https://api.github.com/repos/FabricioPRZ/ORVIA/releases/latest";
    const FILES: &str = "https://github.com/FabricioPRZ/ORVIA/releases/download/";

    /// Instalador ya descargado y comprobado.
    pub struct Installer {
        file: PathBuf,
        package: Package,
    }

    /// Lo que publica GitHub de un archivo: su dirección, su nombre y su huella SHA-256.
    fn asset(release: &Value, package: Package) -> Option<(String, String, String)> {
        let end = if package == Package::Msi { ".msi" } else { "-setup.exe" };
        release["assets"].as_array()?.iter().find_map(|a| {
            let name = a["name"].as_str().filter(|n| n.ends_with(end) && !n.contains(['/', '\\', ':']))?;
            let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(FILES))?;
            let hash = a["digest"].as_str()?.strip_prefix("sha256:")?;
            Some((url.into(), name.into(), hash.to_lowercase()))
        })
    }

    /// `curl` viene con Windows 10 y 11.
    fn curl(args: &[&str]) -> io::Result<Vec<u8>> {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let out = command(Path::new(&system).join(r"System32\curl.exe"))
            .args(["-fsSL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "-A", "ORVIA"])
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()?;
        if out.status.success() {
            return Ok(out.stdout);
        }
        Err(io::Error::other(format!("curl: {}", String::from_utf8_lossy(&out.stderr).trim())))
    }

    /// Descarga la última versión y comprueba que llegó completa.
    pub fn download(package: Package) -> io::Result<Installer> {
        let release: Value = serde_json::from_slice(&curl(&["--max-time", "60", LATEST])?)?;
        let (url, name, hash) =
            asset(&release, package).ok_or_else(|| io::Error::other("la versión no trae instalador"))?;
        let dir = std::env::temp_dir().join("orvia-update");
        fs::create_dir_all(&dir)?;
        let file = dir.join(name);
        curl(&["--max-time", "1200", "-o", &file.to_string_lossy(), &url])?;
        let found: String = Sha256::digest(fs::read(&file)?).iter().map(|b| format!("{b:02x}")).collect();
        if found != hash {
            let _ = fs::remove_file(&file);
            return Err(io::Error::other("la descarga llegó dañada"));
        }
        Ok(Installer { file, package })
    }

    impl Installer {
        /// Lo abre y vuelve enseguida: ORVIA debe cerrarse para que pueda sustituirla. Al terminar
        /// abre la versión nueva; con el `.msi`, también la anterior si no se dio permiso.
        pub fn run(self) -> io::Result<()> {
            if self.package == Package::Msi {
                let line = format!(
                    r#"/C "start /wait "" msiexec /i "{}" /passive AUTOLAUNCHAPP=True || start "" "{}"""#,
                    self.file.display(),
                    std::env::current_exe()?.display()
                );
                return command("cmd").raw_arg(line).spawn().map(drop);
            }
            command(&self.file).args(["/P", "/R", "/UPDATE"]).spawn().map(drop)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde_json::json;

        #[test]
        fn picks_the_same_kind_of_installer() {
            let file = |name: &str, url: &str| {
                json!({ "name": name, "digest": "sha256:AB", "browser_download_url": format!("{url}{name}") })
            };
            let release = json!({ "assets": [
                file("ORVIA_1.0.0_amd64.deb", FILES),
                file("ORVIA_1.0.0_x64-setup.exe", FILES),
                file("ORVIA_1.0.0_x64_en-US.msi", FILES),
            ] });
            let name = |package| asset(&release, package).unwrap().1;
            assert_eq!(name(Package::Setup), "ORVIA_1.0.0_x64-setup.exe");
            assert_eq!(name(Package::Msi), "ORVIA_1.0.0_x64_en-US.msi");
            assert_eq!(asset(&release, Package::Setup).unwrap().2, "ab");
            let foreign = json!({ "assets": [file("x-setup.exe", "https://example.com/")] });
            assert!(asset(&foreign, Package::Setup).is_none());
        }

        /// Con la versión publicada: `cargo test -- --ignored`.
        #[test]
        #[ignore = "necesita internet"]
        fn downloads_the_published_installer() {
            for package in [Package::Setup, Package::Msi] {
                let installer = download(package).unwrap();
                assert!(fs::metadata(&installer.file).unwrap().len() > 1 << 20);
            }
        }
    }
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
