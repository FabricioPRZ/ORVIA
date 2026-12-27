//! Ventanas de un navegador en X11: verlas, cerrarlas, minimizarlas y ponerlas a pantalla completa
//! sin DevTools. En Wayland una app no puede tocar las ventanas de otra.
use std::{path::Path, time::Duration};
use x11rb::{
    connection::Connection,
    protocol::{
        xproto::{
            Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, Window,
        },
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

pub struct Windows {
    x: RustConnection,
    root: Window,
    /// El navegador añade la carpeta del perfil al nombre de su ventana, también desde Flatpak.
    mark: String,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

impl Windows {
    /// `None` si el escritorio no es X11.
    pub fn of(profile: &Path) -> Option<Self> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return None;
        }
        let (x, screen) = x11rb::connect(None).ok()?;
        let root = x.setup().roots[screen].root;
        Some(Self { x, root, mark: format!("({})", profile.display()) })
    }

    fn atom(&self, name: &str) -> Result<Atom> {
        Ok(self.x.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }

    /// De la más antigua a la más reciente.
    pub fn list(&self) -> Vec<Window> {
        self.try_list().unwrap_or_default()
    }

    fn try_list(&self) -> Result<Vec<Window>> {
        let clients = self.atom("_NET_CLIENT_LIST")?;
        let all = self.x.get_property(false, self.root, clients, AtomEnum::WINDOW, 0, 1024)?.reply()?;
        let ours = |&window: &Window| {
            let class = self.x.get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 1024);
            // La ventana puede cerrarse entre una pregunta y otra
            class.ok().and_then(|c| c.reply().ok())
                .is_some_and(|c| String::from_utf8_lossy(&c.value).contains(&self.mark))
        };
        Ok(all.value32().into_iter().flatten().filter(ours).collect())
    }

    /// Pide algo al gestor de ventanas, como lo haría una barra de tareas.
    fn ask(&self, window: Window, message: &str, data: [u32; 5]) -> Result<()> {
        let event = ClientMessageEvent::new(32, window, self.atom(message)?, data);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.x.send_event(false, self.root, mask, event)?;
        self.x.flush()?;
        Ok(())
    }

    fn each(&self, action: impl Fn(Window) -> Result<()>) {
        for window in self.list() {
            if let Err(e) = action(window) {
                tracing::warn!("ventana del navegador: {e}");
            }
        }
    }

    pub fn close(&self) {
        self.each(|w| self.ask(w, "_NET_CLOSE_WINDOW", [0, 2, 0, 0, 0]));
    }

    pub fn minimize(&self) {
        self.each(|w| self.ask(w, "WM_CHANGE_STATE", [3, 0, 0, 0, 0]));
    }

    pub fn show(&self) {
        self.each(|w| self.ask(w, "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0]));
    }

    /// Pantalla completa con F11, como lo haría una persona: si la pone el gestor de ventanas, el
    /// navegador deja a la vista sus barras.
    pub fn fill(&self, window: Window) {
        const F11: u8 = 95;
        let press = || -> Result<()> {
            self.ask(window, "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0])?;
            std::thread::sleep(Duration::from_millis(150));
            for event in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
                self.x.xtest_fake_input(event, F11, 0, self.root, 0, 0, 0)?;
            }
            self.x.flush()?;
            Ok(())
        };
        if let Err(e) = press() {
            tracing::warn!("pantalla completa: {e}");
        }
    }

    pub fn is_full(&self, window: Window) -> bool {
        let state = || -> Result<bool> {
            let full = self.atom("_NET_WM_STATE_FULLSCREEN")?;
            let state = self.atom("_NET_WM_STATE")?;
            let now = self.x.get_property(false, window, state, AtomEnum::ATOM, 0, 64)?.reply()?;
            Ok(now.value32().into_iter().flatten().any(|a| a == full))
        };
        state().unwrap_or(false)
    }
}
