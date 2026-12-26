use orvia_api::{Change, Input, Tv, images};
use orvia_core::{App, Home, Target, catalog};
use orvia_database::Database;
use orvia_system::{
    Running,
    browser::{self, Session},
    network::{Network, Wifi},
    programs::{self, Program},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

enum Kind {
    Web(Session),
    Program(Running),
}

struct Open {
    name: String,
    kind: Kind,
}

impl Open {
    fn is_alive(&mut self) -> bool {
        match &mut self.kind {
            Kind::Web(s) => s.is_alive(),
            Kind::Program(p) => p.is_alive(),
        }
    }
    fn close(&mut self) {
        match &mut self.kind {
            Kind::Web(s) => s.close(),
            Kind::Program(p) => p.close(),
        }
    }
    fn controllable(&self) -> bool {
        matches!(&self.kind, Kind::Web(s) if s.controllable())
    }
}

/// Estado compartido entre la pantalla y los teléfonos.
pub struct TvState {
    app: AppHandle,
    dir: PathBuf,
    pub db: Mutex<Database>,
    pub network: Network,
    open: Mutex<Option<Open>>,
    /// Instalaciones por id del catálogo: `None` en curso, `Some` con el error.
    installs: Mutex<HashMap<String, Option<String>>>,
    changes: watch::Sender<()>,
}

#[derive(Clone)]
pub struct SharedTv(Arc<TvState>);

impl std::ops::Deref for SharedTv {
    type Target = TvState;
    fn deref(&self) -> &TvState {
        &self.0
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl TvState {
    pub fn new(app: AppHandle, dir: PathBuf, db: Database) -> SharedTv {
        SharedTv(Arc::new(Self {
            app,
            dir,
            db: Mutex::new(db),
            network: Network::default(),
            open: Mutex::default(),
            installs: Mutex::default(),
            changes: watch::channel(()).0,
        }))
    }

    fn notify(&self, what: &str) {
        let _ = self.app.emit("changed", what);
        self.changes.send_replace(());
    }

    fn show(&self) {
        if let Some(window) = self.app.get_webview_window("main") {
            let _ = window.set_focus();
        }
    }

    pub fn close_app(&self) {
        // Se saca antes de cerrar: el cierre tarda y no debe bloquear al resto
        let open = lock(&self.open).take();
        if let Some(mut open) = open {
            open.close();
            self.notify("state");
        }
        self.show();
    }

    fn finish_install(&self, id: &str, flatpak: &str, name: &str, result: std::io::Result<()>) {
        match result {
            Ok(()) => {
                lock(&self.installs).remove(id);
                let db = lock(&self.db);
                if let Ok(mut home) = db.home() {
                    home.apps.push(App {
                        id: id.into(),
                        name: name.into(),
                        target: Target::Program(flatpak.into()),
                    });
                    // Con la fila llena o ya añadida, queda instalada sin acceso
                    if home.validate().is_ok()
                        && let Err(e) = db.save_home(&home) {
                            tracing::error!("{e}");
                        }
                }
            }
            Err(e) => {
                tracing::warn!("instalar {flatpak}: {e}");
                lock(&self.installs).insert(id.into(), Some("No se pudo instalar".into()));
            }
        }
        self.notify("state");
    }
}

impl SharedTv {
    /// Detecta que la app se cerró por su cuenta.
    pub fn watch_app(self) {
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_secs(1));
                let ended = {
                    let mut open = lock(&self.open);
                    let ended = open.as_mut().is_some_and(|o| !o.is_alive());
                    if ended {
                        *open = None;
                    }
                    ended
                };
                if ended {
                    self.notify("state");
                    self.show();
                }
            }
        });
    }

    pub fn watch_network(self, in_use: impl Fn() -> bool + Send + 'static) {
        if !cfg!(target_os = "linux") {
            return;
        }
        thread::spawn(move || {
            self.network.forget_hotspot();
            loop {
                let before = (self.network.hotspot(), self.network.message());
                let own = lock(&self.db).home().is_ok_and(|h| h.own_network);
                self.network.tick(own, in_use());
                if before != (self.network.hotspot(), self.network.message()) {
                    self.notify("state");
                }
                thread::sleep(Duration::from_secs(3));
            }
        });
    }
}

impl Tv for SharedTv {
    fn input(&self, input: Input) {
        if input == Input::Home {
            let _ = self.app.emit("remote-command", input);
            let tv = self.clone();
            tauri::async_runtime::spawn_blocking(move || tv.close_app());
            return;
        }
        match &*lock(&self.open) {
            Some(Open { kind: Kind::Web(session), .. }) => session.send(input),
            Some(_) => {}
            None => {
                let _ = self.app.emit("remote-command", input);
            }
        }
    }

    fn state(&self) -> Value {
        let home = lock(&self.db).home().unwrap_or_default();
        let open = lock(&self.open)
            .as_ref()
            .map(|o| json!({ "name": o.name, "controllable": o.controllable() }));
        json!({
            "home": home,
            "catalog": catalog(),
            "browser": browser::detect(),
            "open": open,
            "canInstall": programs::can_install(),
            "installs": *lock(&self.installs),
            "wifi": self.network.available() || self.network.hotspot().is_some(),
            "message": self.network.message(),
        })
    }

    fn save_home(&self, home: Home) -> Result<(), String> {
        lock(&self.db).save_home(&home).map_err(|e| e.to_string())?;
        self.notify("state");
        Ok(())
    }

    fn launch(&self, id: &str) -> Result<(), String> {
        let home = lock(&self.db).home().map_err(|e| e.to_string())?;
        let app = home.apps.into_iter().find(|a| a.id == id).ok_or("la app ya no está en la fila")?;
        let previous = lock(&self.open).take();
        if let Some(mut previous) = previous {
            previous.close();
        }
        let kind = match &app.target {
            Target::Web(url) => {
                let browser = browser::detect()
                    .ok_or("Instala Google Chrome, Edge o Firefox para abrir accesos web")?;
                Session::open(&browser, &self.dir, url).map(Kind::Web)
            }
            Target::Program(id) => programs::launch(id).map(Kind::Program),
        }
        .map_err(|e| format!("No se pudo abrir {}: {e}", app.name))?;
        let other = lock(&self.open).replace(Open { name: app.name, kind });
        if let Some(mut other) = other {
            other.close(); // dos teléfonos abrieron algo a la vez
        }
        self.notify("state");
        Ok(())
    }

    fn programs(&self) -> Vec<Program> {
        programs::installed()
    }

    fn install(&self, id: &str) -> Result<(), String> {
        // Solo programas del catálogo: el teléfono no puede pedir otros
        let entry = catalog().iter().find(|e| e.id == id).ok_or("no está en el catálogo")?;
        let flatpak = entry.flatpak.as_deref().ok_or("es un acceso web")?;
        if !programs::can_install() {
            return Err("Falta Flatpak en este equipo".into());
        }
        if matches!(lock(&self.installs).insert(id.into(), None), Some(None)) {
            return Ok(()); // ya se está instalando
        }
        self.notify("state");
        let tv = self.clone();
        thread::spawn(move || {
            let result = programs::install_flatpak(flatpak);
            tv.finish_install(&entry.id, flatpak, &entry.name, result);
        });
        Ok(())
    }

    fn networks(&self) -> Result<Vec<Wifi>, String> {
        self.network.networks().map_err(|e| e.to_string())
    }

    fn connect(&self, ssid: String, password: String) -> Result<(), String> {
        self.network.request(ssid, password)?;
        self.notify("state");
        Ok(())
    }

    fn changed(&self, change: Change) {
        self.notify(match change {
            Change::Wallpaper => "wallpaper",
            Change::Photos => "photos",
        });
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    fn images_dir(&self) -> PathBuf {
        self.dir.clone()
    }
}

/// Ejecuta fuera del hilo de la interfaz lo que puede tardar.
async fn run<T: Send + 'static>(
    app: AppHandle,
    task: impl FnOnce(SharedTv) -> T + Send + 'static,
) -> Result<T, String> {
    let tv = app.state::<SharedTv>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || task(tv)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn tv_state(app: AppHandle) -> Result<Value, String> {
    run(app, |tv| tv.state()).await
}

#[tauri::command]
pub async fn launch(app: AppHandle, id: String) -> Result<(), String> {
    run(app, move |tv| tv.launch(&id)).await?
}

#[tauri::command]
pub async fn photos(app: AppHandle) -> Result<Vec<u64>, String> {
    run(app, |tv| images::photos(&tv.dir)).await
}

#[tauri::command]
pub async fn photo(app: AppHandle, id: u64) -> Result<tauri::ipc::Response, String> {
    let bytes = run(app, move |tv| std::fs::read(images::photo_path(&tv.dir, id))).await?;
    Ok(tauri::ipc::Response::new(bytes.unwrap_or_default()))
}

/// Bytes vacíos si todavía no hay foto.
#[tauri::command]
pub async fn wallpaper(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let bytes = run(app, |tv| std::fs::read(images::wallpaper_path(&tv.dir))).await?;
    Ok(tauri::ipc::Response::new(bytes.unwrap_or_default()))
}
