//! Programas instalados. El teléfono solo ve identificadores: nunca envía rutas ni comandos.
use crate::process::{Running, command};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Program {
    pub id: String,
    pub name: String,
    #[serde(skip)]
    launch: Vec<String>,
}

/// Lista ordenada por nombre y sin identificadores repetidos.
pub fn installed() -> Vec<Program> {
    let mut programs: Vec<Program> = Vec::new();
    for dir in folders() {
        scan(&dir, &dir, 0, &mut programs);
    }
    programs.sort_by_key(|p| p.name.to_lowercase());
    programs
}

pub fn launch(id: &str) -> io::Result<Running> {
    let program = installed()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| io::Error::other("el programa no está instalado"))?;
    let mut cmd = command(&program.launch[0]);
    cmd.args(&program.launch[1..]);
    // El .desktop de Flatpak ejecuta `flatpak run … id`: se cierra por su identificador
    let is_flatpak = program.launch[0].ends_with("flatpak");
    Ok(Running::spawn(cmd, is_flatpak.then(|| program.id.clone()))?.launcher(program.name))
}

fn scan(root: &Path, dir: &Path, depth: usize, out: &mut Vec<Program>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        if let Some(program) = read(root, &path) {
            // Las carpetas del usuario van primero y ganan
            if !out.iter().any(|p| p.id == program.id) {
                out.push(program);
            }
        } else if path.is_dir() && depth < 3 {
            scan(root, &path, depth + 1, out);
        }
    }
}

#[cfg(target_os = "linux")]
fn folders() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let data = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    let system = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let mut dirs = vec![data.clone(), format!("{data}/flatpak/exports/share")];
    dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(String::from));
    for extra in [
        "/var/lib/flatpak/exports/share",
        "/usr/local/share",
        "/usr/share",
        "/var/lib/snapd/desktop",
    ] {
        dirs.push(extra.into());
    }
    dirs.into_iter().map(|d| Path::new(&d).join("applications")).collect()
}

#[cfg(target_os = "linux")]
fn read(root: &Path, path: &Path) -> Option<Program> {
    if path.extension()? != "desktop" {
        return None;
    }
    let id = path.strip_prefix(root).ok()?.with_extension("");
    let id = id.to_string_lossy().replace('/', "-");
    parse_desktop(&id, &fs::read_to_string(path).ok()?)
}

#[cfg(any(target_os = "linux", test))]
fn parse_desktop(id: &str, text: &str) -> Option<Program> {
    let mut lines = text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1);
    let (mut name, mut local, mut exec) = (None, None, None);
    for line in lines.by_ref().take_while(|l| !l.starts_with('[')) {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "Name" => name = Some(value),
            "Name[es]" => local = Some(value),
            "Exec" => exec = Some(value),
            "Type" if value != "Application" => return None,
            "NoDisplay" | "Hidden" | "Terminal" if value == "true" => return None,
            _ => {}
        }
    }
    let launch = split_exec(exec?);
    (!launch.is_empty()).then_some(Program { id: id.into(), name: local.or(name)?.into(), launch })
}

/// Separa `Exec` en argumentos y quita los códigos de campo (%U, %f…). No usa un shell.
#[cfg(any(target_os = "linux", test))]
fn split_exec(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current: Option<String> = None;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                current.get_or_insert_default();
            }
            '\\' if quoted => current.get_or_insert_default().extend(chars.next()),
            ' ' if !quoted => args.extend(current.take()),
            '%' if !quoted => {
                if chars.next() == Some('%') {
                    current.get_or_insert_default().push('%');
                }
            }
            c => current.get_or_insert_default().push(c),
        }
    }
    args.extend(current);
    // Marcas que Flatpak añade para reenviar archivos
    args.retain(|a| a != "@@" && a != "@@u" && a != "--file-forwarding");
    args
}

#[cfg(windows)]
fn folders() -> Vec<PathBuf> {
    ["APPDATA", "ProgramData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| Path::new(&d).join("Microsoft/Windows/Start Menu/Programs"))
        .collect()
}

#[cfg(windows)]
fn read(root: &Path, path: &Path) -> Option<Program> {
    if path.extension()? != "lnk" {
        return None;
    }
    Some(Program {
        id: path.strip_prefix(root).ok()?.to_string_lossy().into_owned(),
        name: path.file_stem()?.to_string_lossy().into_owned(),
        // explorer.exe resuelve el acceso directo igual que el menú Inicio
        launch: vec!["explorer.exe".into(), path.to_string_lossy().replace('/', "\\")],
    })
}

#[cfg(target_os = "macos")]
fn folders() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    vec![
        Path::new(&home).join("Applications"),
        "/Applications".into(),
        "/System/Applications".into(),
    ]
}

#[cfg(target_os = "macos")]
fn read(root: &Path, path: &Path) -> Option<Program> {
    if path.extension()? != "app" {
        return None;
    }
    Some(Program {
        id: path.strip_prefix(root).ok()?.to_string_lossy().into_owned(),
        name: path.file_stem()?.to_string_lossy().into_owned(),
        launch: vec!["/usr/bin/open".into(), "-W".into(), path.to_string_lossy().into_owned()],
    })
}

/// Instala un programa del catálogo para este usuario, sin permisos de administrador.
#[cfg(target_os = "linux")]
pub fn install_flatpak(id: &str) -> io::Result<()> {
    let run = |args: &[&str]| -> io::Result<()> {
        let out = command("flatpak").args(args).stderr(std::process::Stdio::piped()).output()?;
        if out.status.success() {
            return Ok(());
        }
        Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_owned()))
    };
    let repo = "https://dl.flathub.org/repo/flathub.flatpakrepo";
    run(&["remote-add", "--user", "--if-not-exists", "flathub", repo])?;
    run(&["install", "--user", "--noninteractive", "-y", "flathub", id])
}

#[cfg(not(target_os = "linux"))]
pub fn install_flatpak(_: &str) -> io::Result<()> {
    Err(io::Error::other("el catálogo de programas solo está disponible en Linux"))
}

pub fn can_install() -> bool {
    cfg!(target_os = "linux") && command("flatpak").arg("--version").status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_desktop_files() {
        let text = "# hola\n[Desktop Entry]\nType=Application\nName=Files\nName[es]=Archivos\n\
            Exec=/usr/bin/flatpak run --command=x --file-forwarding org.x.Files @@u %U @@\n\
            [Desktop Action new]\nName=Otra\nExec=otra\n";
        let p = parse_desktop("org.x.Files", text).unwrap();
        assert_eq!(p.name, "Archivos");
        assert_eq!(p.launch, ["/usr/bin/flatpak", "run", "--command=x", "org.x.Files"]);
        assert!(parse_desktop("x", "[Desktop Entry]\nName=X\nExec=x\nNoDisplay=true\n").is_none());
    }

    #[test]
    fn splits_exec_without_a_shell() {
        assert_eq!(split_exec(r#""/opt/My App/run" --a="b \"c\"" 100%% %F; rm"#),
            ["/opt/My App/run", "--a=b \"c\"", "100%", ";", "rm"]);
    }
}
