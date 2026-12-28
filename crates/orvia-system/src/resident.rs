//! Navegador tal cual que sigue abierto, sin ventanas, entre una app y la siguiente. Se maneja por
//! fuera, con las ventanas del escritorio y su reproductor: ninguna página puede notarlo.
#[cfg(target_os = "linux")]
pub(crate) use linux::Resident;

/// Fuera de Linux cada app abre y cierra su propio navegador.
#[cfg(windows)]
pub(crate) use crate::desk::Resident;
#[cfg(target_os = "macos")]
pub(crate) enum Resident {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::{browser::{Media, Playing, inner_pid}, player::Player, windows::Windows};
    use std::{
        path::PathBuf,
        process::Command,
        sync::{Arc, Mutex, MutexGuard},
        thread,
        time::{Duration, Instant},
    };

    /// Lo que tarda en aparecer la primera ventana en un disco lento.
    const FIRST_WINDOW: Duration = Duration::from_secs(90);

    #[derive(Clone, Copy, PartialEq)]
    enum Stage {
        Resting,
        Opening(Instant),
        Open,
    }

    pub(crate) struct Resident {
        windows: Windows,
        player: Mutex<Option<Player>>,
        profile: PathBuf,
        stage: Mutex<Stage>,
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(|e| e.into_inner())
    }

    impl Resident {
        /// `None` si el escritorio no deja manejar ventanas de otros programas.
        pub fn new(profile: PathBuf) -> Option<Arc<Self>> {
            Some(Arc::new(Self {
                windows: Windows::of(&profile)?,
                player: Mutex::new(Player::new()),
                profile,
                stage: Mutex::new(Stage::Resting),
            }))
        }

        /// Pasa una página al navegador que ya está abierto.
        pub fn hand_over(self: &Arc<Self>, mut command: Command) {
            match command.spawn() {
                Ok(mut child) => { thread::spawn(move || child.wait()); }
                Err(e) => tracing::warn!("abrir la página: {e}"),
            }
            self.expect_window();
        }

        /// Espera la ventana nueva y la deja a pantalla completa.
        pub fn expect_window(self: &Arc<Self>) {
            let opening = Stage::Opening(Instant::now());
            *lock(&self.stage) = opening;
            let this = self.clone();
            thread::spawn(move || {
                let start = Instant::now();
                while start.elapsed() < FIRST_WINDOW && *lock(&this.stage) == opening {
                    let Some(window) = this.windows.list().pop() else {
                        thread::sleep(Duration::from_millis(100));
                        continue;
                    };
                    *lock(&this.stage) = Stage::Open;
                    // La primera ventana no siempre obedece a `--kiosk`. F11 alterna: solo se pulsa si
                    // tras darle tiempo sigue sin ocupar la pantalla
                    for _ in 0..3 {
                        thread::sleep(Duration::from_millis(700));
                        if *lock(&this.stage) != Stage::Open || this.windows.is_full(window) {
                            break;
                        }
                        this.windows.fill(window);
                    }
                    return;
                }
            });
        }

        /// Hay una página abierta, o está por aparecer.
        pub fn in_use(&self) -> bool {
            let stage = *lock(&self.stage);
            match stage {
                Stage::Resting => false,
                Stage::Opening(since) => since.elapsed() < FIRST_WINDOW,
                Stage::Open => !self.windows.list().is_empty(),
            }
        }

        pub fn is_resting(&self) -> bool {
            *lock(&self.stage) == Stage::Resting
        }

        /// Cierra las páginas y deja el navegador abierto. Falso si no se pudo.
        pub fn rest(&self) -> bool {
            let before = std::mem::replace(&mut *lock(&self.stage), Stage::Resting);
            if matches!(before, Stage::Opening(_)) {
                return false; // la ventana aparecería después
            }
            self.windows.close();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(3) {
                if self.windows.list().is_empty() {
                    return true;
                }
                thread::sleep(Duration::from_millis(50));
            }
            false // alguna página pregunta si de verdad quieres salir
        }

        pub fn hide(&self, hidden: bool) {
            if hidden { self.windows.minimize() } else { self.windows.show() }
        }

        pub fn playing(&self) -> Option<Playing> {
            lock(&self.player).as_mut()?.playing(&inner_pid(&self.profile)?)
        }

        pub fn media(&self, action: Media) -> bool {
            let pid = inner_pid(&self.profile);
            pid.is_some_and(|pid| lock(&self.player).as_ref().is_some_and(|p| p.control(&pid, action)))
        }
    }
}
