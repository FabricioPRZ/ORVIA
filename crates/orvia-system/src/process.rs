use std::{
    io,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// Un programa abierto por ORVIA. Al cerrarlo caen también sus procesos hijos.
pub struct Running {
    child: Child,
    flatpak: Option<String>,
    started: Instant,
    /// Un lanzador puede terminar enseguida y dejar el programa abierto (Windows, Steam…).
    launcher: bool,
    detached: bool,
    /// Nombre con el que macOS puede cerrar la app.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    app_name: Option<String>,
}

pub(crate) fn command(program: impl AsRef<Path>) -> Command {
    let mut command = Command::new(program.as_ref());
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Un AppImage apunta estas variables a sus propias librerías y rompe otros programas
    if let Some(dir) = std::env::var_os("APPDIR").and_then(|d| d.into_string().ok()) {
        for (key, value) in std::env::vars_os() {
            if value.to_string_lossy().contains(&dir) {
                if key == "PATH" || key == "XDG_DATA_DIRS" {
                    let clean: Vec<_> =
                        std::env::split_paths(&value).filter(|p| !p.starts_with(&dir)).collect();
                    if let Ok(clean) = std::env::join_paths(clean) {
                        command.env(key, clean);
                    }
                } else {
                    command.env_remove(key);
                }
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

impl Running {
    pub(crate) fn spawn(mut command: Command, flatpak: Option<String>) -> io::Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        Ok(Self {
            child: command.spawn()?,
            flatpak,
            started: Instant::now(),
            launcher: false,
            detached: false,
            app_name: None,
        })
    }

    pub(crate) fn launcher(mut self, app_name: String) -> Self {
        self.launcher = true;
        self.app_name = Some(app_name);
        self
    }

    pub fn is_alive(&mut self) -> bool {
        if self.detached {
            return true;
        }
        match self.child.try_wait() {
            Ok(None) => true,
            // explorer.exe devuelve 1 aunque abra bien el programa
            Ok(Some(status)) if self.launcher && (status.success() || cfg!(windows)) => {
                self.detached = self.started.elapsed() < Duration::from_secs(5);
                self.detached
            }
            _ => false,
        }
    }

    /// Pide el cierre solo al programa, no a sus procesos hijos, y espera a que termine.
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn ask_to_close(&mut self, limit: Duration) {
        if !self.is_alive() || self.detached {
            return;
        }
        #[cfg(unix)]
        // SAFETY: el proceso sigue vivo y sin recoger, así que el número es suyo
        unsafe {
            libc::kill(self.child.id() as libc::pid_t, libc::SIGTERM)
        };
        #[cfg(windows)]
        let _ = command("taskkill").args(["/PID", &self.child.id().to_string()]).status();
        self.wait(limit);
    }

    /// Pide el cierre y, si no llega en 3 segundos, lo fuerza.
    pub fn close(&mut self) {
        let limit = Duration::from_secs(3);
        if let Some(id) = &self.flatpak {
            let _ = command("flatpak").args(["kill", id]).status();
        }
        #[cfg(target_os = "macos")]
        if let Some(name) = &self.app_name {
            let quit = format!("quit app \"{}\"", name.replace(['"', '\\'], ""));
            let _ = command("/usr/bin/osascript").args(["-e", &quit]).status();
        }
        // Sin proceso propio que cerrar: basta con volver a la pantalla de ORVIA
        if !self.is_alive() || self.detached {
            return;
        }
        #[cfg(unix)]
        {
            let group = self.child.id() as libc::pid_t;
            // SAFETY: solo envía una señal al grupo que creó `spawn` y que sigue vivo
            unsafe { libc::killpg(group, libc::SIGTERM) };
            if self.wait(limit) {
                return;
            }
            // SAFETY: igual que arriba; el proceso aún no se ha recogido
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
        #[cfg(windows)]
        {
            let pid = self.child.id().to_string();
            let _ = command("taskkill").args(["/T", "/PID", &pid]).status();
            if self.wait(limit) {
                return;
            }
            let _ = command("taskkill").args(["/T", "/F", "/PID", &pid]).status();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn wait(&mut self, limit: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if !self.is_alive() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn closes_the_whole_group() {
        let mut shell = command("sh");
        shell.args(["-c", "sleep 60 & wait"]);
        let mut running = Running::spawn(shell, None).unwrap();
        assert!(running.is_alive());
        running.close();
        assert!(!running.is_alive());
    }
}
