use std::{
    io,
    path::Path,
    process::{Child, Command, Stdio},
};

/// Un programa abierto por ORVIA. Al cerrarlo caen también sus procesos hijos.
pub struct Running {
    child: Child,
    flatpak: Option<String>,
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
        Ok(Self { child: command.spawn()?, flatpak })
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn close(&mut self) {
        if let Some(id) = &self.flatpak {
            let _ = command("flatpak").args(["kill", id]).status();
        }
        if !self.is_alive() {
            return;
        }
        #[cfg(unix)]
        {
            let group = self.child.id() as libc::pid_t;
            // SAFETY: solo envía una señal al grupo que creó `spawn` y que sigue vivo
            unsafe { libc::killpg(group, libc::SIGTERM) };
            for _ in 0..30 {
                if !self.is_alive() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            // SAFETY: igual que arriba; el proceso aún no se ha recogido
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
        #[cfg(windows)]
        let _ = command("taskkill").args(["/T", "/F", "/PID", &self.child.id().to_string()]).status();
        let _ = self.child.kill();
        let _ = self.child.wait();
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
