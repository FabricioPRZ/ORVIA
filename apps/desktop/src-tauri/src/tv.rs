use orvia_api::{Bytes, Change, Input, Media, ProfileAction, Tv, images::{self, Wallpaper}};
use orvia_core::{App, CatalogEntry, Home, Kind as AppKind, Profile, Recent, Target, catalog};
use orvia_database::Database;
use orvia_system::{
    Running,
    browser::{self, Browser, Playing, Session},
    feeds::{self, Club, Game, Headline},
    native::Native,
    network::{Network, Wifi},
    programs::{self, Program},
    update,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

enum Kind {
    Web(Session),
    Program(Running),
}

struct Open {
    id: String,
    name: String,
    kind: Kind,
    /// Abierta solo para iniciar sesión.
    signing_in: bool,
}

impl Open {
    /// Navegador sin DevTools: se maneja con el ratón y el teclado del sistema.
    fn is_plain(&self) -> bool {
        matches!(&self.kind, Kind::Web(s) if !s.controllable())
    }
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
}

/// App de música: sigue sonando, minimizada, al volver al inicio.
struct Music {
    id: String,
    name: String,
    session: Session,
    front: bool,
    playing: Option<Playing>,
}

/// Estado compartido entre la pantalla y los teléfonos.
pub struct TvState {
    app: AppHandle,
    dir: PathBuf,
    /// Extensión que bloquea anuncios, incluida con ORVIA.
    adblock: Option<PathBuf>,
    pub db: Mutex<Database>,
    pub network: Network,
    open: Mutex<Option<Open>>,
    music: Mutex<Option<Music>>,
    /// Navegador abierto y minimizado: abrir la siguiente app web no espera a que arranque.
    parked: Mutex<Option<Session>>,
    native: Native,
    /// Instalaciones por id del catálogo: `None` en curso, `Some` con el error.
    installs: Mutex<HashMap<String, Option<String>>>,
    /// Fotos enviadas para verlas ahora; no se guardan.
    shown: Mutex<Vec<Bytes>>,
    changes: watch::Sender<()>,
}

const MAX_PROFILES: usize = 6;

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
        let adblock = app.path().resource_dir().ok().map(|d| d.join("adblock"));
        SharedTv(Arc::new(Self {
            adblock: adblock.filter(|d| d.join("manifest.json").is_file()),
            app,
            dir,
            db: Mutex::new(db),
            network: Network::default(),
            open: Mutex::default(),
            music: Mutex::default(),
            parked: Mutex::default(),
            native: Native::default(),
            installs: Mutex::default(),
            shown: Mutex::default(),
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
        if let Some(open) = open {
            self.put_away(open);
        }
        self.hide_music();
        self.notify("state");
        self.show();
    }

    /// Aspecto que se ve con esos ajustes: el de la escena puesta o el del perfil.
    fn wallpaper_of(&self, profile: u64, home: &Home) -> Wallpaper {
        match home.scenes.iter().find(|s| Some(s.id) == home.scene) {
            Some(scene) => Wallpaper::of_scene(&self.dir, profile, scene.id, scene.wallpaper.clone()),
            None => Wallpaper::of_profile(&self.dir, profile),
        }
    }

    /// Recuerda lo abierto para «Seguir viendo».
    fn remember(&self, app: &App, name: Option<String>) {
        let db = lock(&self.db);
        let known = || db.recents().ok()?.into_iter().find(|r| r.id == app.id).map(|r| r.name);
        let name = name.or_else(known).unwrap_or_else(|| app.name.clone());
        if let Err(e) = db.add_recent(Recent { id: app.id.clone(), name }) {
            tracing::warn!("recordar lo abierto: {e}");
        }
    }

    fn block_ads(&self) -> bool {
        lock(&self.db).home().map_or(true, |h| h.block_ads)
    }

    /// Cierra lo que estaba abierto, o deja su navegador listo para la siguiente app.
    fn put_away(&self, mut open: Open) {
        if let Kind::Web(session) = &mut open.kind
            && session.blocks_ads() == self.block_ads()
            && browser::can_park()
            && session.park()
        {
            let Kind::Web(session) = open.kind else { return };
            let other = lock(&self.parked).replace(session);
            if let Some(mut other) = other {
                other.close();
            }
            return;
        }
        open.close();
    }

    fn close_parked(&self) {
        let parked = lock(&self.parked).take();
        if let Some(mut parked) = parked {
            parked.close();
        }
    }

    /// Al salir de ORVIA no queda nada abierto.
    pub fn close_all(&self) {
        self.close_app();
        self.close_music();
        self.close_parked();
    }

    fn busy(&self) -> bool {
        lock(&self.open).is_some() || lock(&self.music).as_ref().is_some_and(|m| m.front)
    }

    fn hide_music(&self) {
        if let Some(music) = lock(&self.music).as_mut().filter(|m| m.front) {
            music.session.hide(true);
            music.front = false;
        }
    }

    /// Sitio de la ventana recién bloqueada en la página abierta.
    fn blocked(&self) -> Option<String> {
        match lock(&self.open).as_ref() {
            Some(Open { kind: Kind::Web(session), .. }) => session.blocked(),
            _ => None,
        }
    }

    /// La página abierta es la de iniciar sesión de Google.
    fn at_google(&self) -> bool {
        match lock(&self.open).as_ref() {
            Some(Open { kind: Kind::Web(session), .. }) => session.at_google(),
            Some(_) => false,
            None => lock(&self.music).as_ref().is_some_and(|m| m.front && m.session.at_google()),
        }
    }

    /// Las apps de Cine se abren sin estar en la fila; los programas sí deben estar añadidos.
    fn find_app(&self, id: &str) -> Result<App, String> {
        if id.starts_with("url:") {
            return App::from_link(id).ok_or_else(|| "Esa dirección no es válida".into());
        }
        let home = lock(&self.db).home().map_err(|e| e.to_string())?;
        self.find_app_in(&home, id).ok_or_else(|| "la app ya no existe".into())
    }

    fn find_app_in(&self, home: &Home, id: &str) -> Option<App> {
        if id.starts_with("url:") {
            return App::from_link(id);
        }
        let from_catalog = || catalog().iter().find(|e| e.id == id && e.flatpak.is_none());
        home.apps.iter().find(|a| a.id == id).cloned().or_else(|| from_catalog().and_then(App::from_catalog))
    }

    pub fn close_music(&self) {
        let music = lock(&self.music).take();
        if let Some(mut music) = music {
            music.session.close();
            self.notify("state");
        }
    }

    /// Actualiza lo que suena. Verdadero si algo cambió.
    fn refresh_music(&self) -> bool {
        let mut slot = lock(&self.music);
        let Some(music) = slot.as_mut() else { return false };
        if !music.session.is_alive() {
            let ended = slot.take();
            drop(slot); // el navegador puede seguir abierto sin ventanas, y tarda en cerrarse
            if let Some(mut music) = ended {
                music.session.close();
            }
            return true;
        }
        let playing = music.session.playing();
        let changed = playing != music.playing;
        music.playing = playing;
        changed
    }

    fn open_web(&self, app: App, url: &str) -> Result<(), String> {
        let browser = browser::detect().ok_or("Instala Brave para abrir las apps web")?;
        let entry = catalog().iter().find(|e| e.id == app.id).or_else(|| CatalogEntry::of_page(url));
        let is_music = entry.is_some_and(|e| e.kind == Some(AppKind::Music));
        let failed = |e| format!("No se pudo abrir {}: {e}", app.name);
        let block_ads = self.block_ads();
        // En el navegador tal cual funciona todo: iniciar sesión con Google y las páginas que no
        // reproducen si notan DevTools o el bloqueador de ORVIA. La música además necesita que se
        // pueda esconder y recuperar su ventana
        let plain = self.native.ready() && (!is_music || browser::has_windows());
        if !is_music {
            // La música se pausa para no mezclarse con el video
            if let Some(music) = lock(&self.music).as_ref() {
                music.session.media(Media::Pause);
            }
            self.hide_music();
            let mut parked = lock(&self.parked).take();
            let ready = parked.as_mut().is_some_and(|s| s.is_alive() && s.controllable() != plain);
            let session = match parked {
                Some(session) if ready => {
                    session.open_url(url);
                    session
                }
                other => {
                    if let Some(mut broken) = other {
                        broken.close();
                    }
                    self.start_web(&browser, plain, block_ads, url, false).map_err(failed)?
                }
            };
            self.set_open(Open { id: app.id, name: app.name, kind: Kind::Web(session), signing_in: false });
            return Ok(());
        }
        if let Some(music) = lock(&self.music).as_mut()
            && music.id == app.id && music.session.is_alive() {
                music.session.hide(false);
                music.front = true;
                return Ok(());
            }
        self.close_music();
        let session = self.start_web(&browser, plain, block_ads, url, true).map_err(failed)?;
        let music = Music { id: app.id, name: app.name, session, front: true, playing: None };
        let other = lock(&self.music).replace(music);
        if let Some(mut other) = other {
            other.session.close();
        }
        Ok(())
    }

    fn start_web(
        &self, browser: &Browser, plain: bool, block_ads: bool, url: &str, music: bool,
    ) -> std::io::Result<Session> {
        if plain {
            return Session::open_plain(browser, &self.dir, block_ads, Some(url), music);
        }
        Session::open(browser, &self.dir, self.adblock.as_deref(), block_ads, url, music)
    }

    /// Un botón del teléfono, para la página que está a la vista.
    fn send_web(&self, session: &Session, input: Input) {
        if session.controllable() {
            return session.send(input);
        }
        match input {
            Input::Back => self.native.send(Input::PageBack),
            // Mejor el reproductor que la barra espaciadora: pulsaría el botón que tenga el foco
            Input::Play if session.media(Media::Toggle) => {}
            other => self.native.send(other),
        }
    }

    fn set_open(&self, open: Open) {
        let other = lock(&self.open).replace(open);
        if let Some(mut other) = other {
            other.close(); // dos teléfonos abrieron algo a la vez
        }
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
    fn wait_until_parked(&self, limit: Duration) {
        let start = Instant::now();
        while start.elapsed() < limit
            && !self.busy()
            && lock(&self.parked).as_ref().is_some_and(|s| !s.is_resting())
        {
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Al minimizarse el navegador, el foco puede quedarse sin ventana.
    fn focus_if_idle(&self) {
        thread::sleep(Duration::from_millis(250));
        if !self.busy() {
            self.show();
        }
    }

    /// Vuelve a la pantalla de ORVIA.
    pub fn go_home(&self) {
        self.close_app();
        self.wait_until_parked(Duration::from_secs(3));
        self.focus_if_idle();
        if lock(&self.parked).is_none() {
            self.clone().warm_up(); // hubo que cerrar el que estaba preparado
        }
    }

    /// Abre el navegador por adelantado, detrás de ORVIA, para que la primera app no espere.
    pub fn warm_up(self) {
        if !browser::can_park() {
            return;
        }
        thread::spawn(move || {
            // Primero ORVIA: en un disco lento los dos a la vez tardarían más
            thread::sleep(Duration::from_secs(8));
            let Some(browser) = browser::detect() else { return };
            let window = self.app.get_webview_window("main");
            let on_top = |on| if let Some(w) = &window { let _ = w.set_always_on_top(on); };
            let block_ads = self.block_ads();
            let plain = self.native.ready();
            {
                // Con el candado puesto, una app que se abra ahora espera y usa este navegador
                let mut parked = lock(&self.parked);
                if self.busy() || parked.is_some() {
                    return;
                }
                if plain {
                    // Arranca sin ventanas: no hay nada que tapar
                    match Session::open_plain(&browser, &self.dir, block_ads, None, false) {
                        Ok(session) => *parked = Some(session),
                        Err(e) => tracing::warn!("preparar el navegador: {e}"),
                    }
                    return;
                }
                on_top(true);
                let adblock = self.adblock.as_deref();
                // Las tareas del navegador necesitan el runtime de Tauri
                let session = tauri::async_runtime::block_on(async {
                    Session::open(&browser, &self.dir, adblock, block_ads, browser::PARKED, false)
                });
                match session {
                    Ok(mut session) => {
                        if session.park() {
                            *parked = Some(session);
                        } else {
                            session.close();
                        }
                    }
                    Err(e) => tracing::warn!("preparar el navegador: {e}"),
                }
            }
            self.wait_until_parked(Duration::from_secs(40));
            on_top(false);
            self.focus_if_idle();
        });
    }

    /// Detecta que la app se cerró por su cuenta.
    pub fn watch_app(self) {
        thread::spawn(move || {
            let mut before = (None, false);
            loop {
                thread::sleep(Duration::from_secs(1));
                let gone = lock(&self.open).take_if(|o| !o.is_alive());
                let ended = gone.is_some();
                if let Some(gone) = gone {
                    let web = matches!(gone.kind, Kind::Web(_));
                    self.put_away(gone); // el navegador puede seguir listo para otra página
                    if web && lock(&self.parked).is_none() {
                        self.clone().warm_up();
                    }
                }
                if lock(&self.parked).as_mut().is_some_and(|s| !s.is_alive() || browser::short_of_memory()) {
                    self.close_parked();
                }
                let music = self.refresh_music();
                let now = (self.blocked(), self.at_google());
                let changed = now != before;
                before = now;
                if ended || music || changed {
                    self.notify("state");
                }
                if ended {
                    self.focus_if_idle();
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
                // Sin internet, una página web tapa el código para volver a conectarse
                if before.0.is_none() && self.network.hotspot().is_some() {
                    let web = matches!(&*lock(&self.open), Some(Open { kind: Kind::Web(_), .. }));
                    if web || lock(&self.music).as_ref().is_some_and(|m| m.front) {
                        self.close_app();
                    }
                }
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
            self.end_show();
            let _ = self.app.emit("remote-command", input);
            let tv = self.clone();
            tauri::async_runtime::spawn_blocking(move || tv.go_home());
            return;
        }
        if matches!(input, Input::VolumeUp | Input::VolumeDown | Input::Mute) {
            #[cfg(target_os = "linux")]
            tauri::async_runtime::spawn_blocking(move || orvia_system::native::volume(&input));
            #[cfg(not(target_os = "linux"))]
            self.native.send(input);
            return;
        }
        match &*lock(&self.open) {
            Some(Open { kind: Kind::Web(session), .. }) => self.send_web(session, input),
            Some(_) => self.native.send(input),
            None => match &*lock(&self.music) {
                Some(music) if music.front => self.send_web(&music.session, input),
                Some(music) if input == Input::Play => {
                    music.session.media(Media::Toggle);
                }
                _ => {
                    let _ = self.app.emit("remote-command", input);
                }
            },
        }
    }

    fn state(&self) -> Value {
        let home = lock(&self.db).home().unwrap_or_default();
        let mut open = lock(&self.open).as_ref().map(|o| {
            let web = matches!(&o.kind, Kind::Web(s) if s.controllable());
            json!({ "name": o.name, "controllable": web || self.native.ready(), "web": web, "signingIn": o.signing_in, "plain": o.is_plain() && !o.signing_in })
        });
        let music = lock(&self.music).as_ref().map(|m| {
            if m.front && open.is_none() {
                let web = m.session.controllable();
                open = Some(json!({ "name": m.name, "controllable": web || self.native.ready(), "web": web, "music": true, "plain": !web }));
            }
            json!({ "app": m.name, "id": m.id, "now": m.playing })
        });
        let (profiles, mut recents) = {
            let db = lock(&self.db);
            (db.profiles().unwrap_or_default(), db.recents().unwrap_or_default())
        };
        recents.retain(|r| self.find_app_in(&home, &r.id).is_some());
        json!({
            "home": home,
            "profile": profiles.active,
            "profiles": profiles.list,
            "recents": recents,
            "show": lock(&self.shown).len(),
            "catalog": catalog(),
            "browser": browser::detect(),
            "open": open,
            "music": music,
            "canInstall": programs::can_install(),
            "installs": *lock(&self.installs),
            "wifi": self.network.available() || self.network.hotspot().is_some(),
            "message": self.network.message(),
            "blocked": self.blocked(),
            "google": self.at_google(),
        })
    }

    fn save_home(&self, home: Home, profile: Option<u64>) -> Result<(), String> {
        let (ads, look) = {
            let db = lock(&self.db);
            let active = db.profiles().map_err(|e| e.to_string())?.active;
            if profile.is_some_and(|p| p != active) {
                return Err("Se cambió de perfil en la TV. Vuelve a intentarlo".into());
            }
            let before = db.home().map_err(|e| e.to_string())?;
            db.save_home(&home).map_err(|e| e.to_string())?;
            let current = self.wallpaper_of(active, &before);
            let file = |id| Wallpaper::of_scene(&self.dir, active, id, None);
            for old in before.scenes.iter().filter(|s| !home.scenes.iter().any(|n| n.id == s.id)) {
                file(old.id).remove();
            }
            // Una escena nueva empieza con el fondo que se ve
            for new in home.scenes.iter().filter(|s| !before.scenes.iter().any(|b| b.id == s.id)) {
                file(new.id).save(&current.bytes()).map_err(|e| e.to_string())?;
            }
            (before.block_ads != home.block_ads, before.scene != home.scene)
        };
        if ads {
            // Seguirían abiertos con el bloqueo anterior
            self.close_music();
            self.close_parked();
        }
        if look {
            self.notify("wallpaper");
        }
        self.notify("state");
        Ok(())
    }

    fn edit_profiles(&self, action: ProfileAction) -> Result<(), String> {
        let failed = |e: orvia_database::DbError| e.to_string();
        let gone = "ese perfil ya no existe";
        let removed = if let ProfileAction::Remove(id) = action { Some(id) } else { None };
        let switched = {
            let db = lock(&self.db);
            let mut profiles = db.profiles().map_err(failed)?;
            let before = profiles.active;
            let shared = db.home().map_err(failed)?;
            match action {
                ProfileAction::Add(name) => {
                    if profiles.list.len() >= MAX_PROFILES {
                        return Err(format!("caben {MAX_PROFILES} perfiles como máximo"));
                    }
                    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64);
                    let id = now.max(profiles.list.iter().map(|p| p.id + 1).max().unwrap_or(1));
                    profiles.list.push(Profile { id, name });
                    profiles.active = id;
                }
                ProfileAction::Rename { id, name } => {
                    profiles.list.iter_mut().find(|p| p.id == id).ok_or(gone)?.name = name;
                }
                ProfileAction::Remove(id) => {
                    if id == 0 {
                        return Err("el primer perfil no se puede quitar".into());
                    }
                    profiles.list.retain(|p| p.id != id);
                    if profiles.active == id {
                        profiles.active = 0;
                    }
                }
                ProfileAction::Use(id) => {
                    profiles.active = profiles.list.iter().find(|p| p.id == id).ok_or(gone)?.id;
                }
            }
            if let Some(id) = removed {
                for scene in db.home_of(id).map_err(failed)?.scenes {
                    Wallpaper::of_scene(&self.dir, id, scene.id, None).remove();
                }
                Wallpaper::of_profile(&self.dir, id).remove();
                db.forget_profile(id).map_err(failed)?;
            }
            db.save_profiles(&profiles).map_err(failed)?;
            if profiles.active != before {
                // Lo que es del equipo y no de una persona se conserva
                let mut home = db.home().map_err(failed)?;
                (home.own_network, home.block_ads) = (shared.own_network, shared.block_ads);
                home.city = home.city.or(shared.city);
                db.save_home(&home).map_err(failed)?;
            }
            profiles.active != before
        };
        if switched {
            self.notify("wallpaper");
        }
        self.notify("state");
        Ok(())
    }

    fn set_scene(&self, id: Option<u64>) -> Result<(), String> {
        let app = {
            let db = lock(&self.db);
            let mut home = db.home().map_err(|e| e.to_string())?;
            home.scene = id;
            home.validate()?;
            db.save_home(&home).map_err(|e| e.to_string())?;
            home.scenes.into_iter().find(|s| Some(s.id) == id).and_then(|s| s.app)
        };
        self.notify("wallpaper");
        self.notify("state");
        match app {
            Some(app) => self.launch(&app, None),
            None => {
                if id.is_some() && self.busy() {
                    self.go_home();
                }
                Ok(())
            }
        }
    }

    fn launch(&self, id: &str, name: Option<String>) -> Result<(), String> {
        let app = self.find_app(id)?;
        self.end_show();
        let previous = lock(&self.open).take();
        if let Some(previous) = previous {
            self.put_away(previous);
        }
        match app.target.clone() {
            Target::Section(section) => {
                self.hide_music();
                self.show();
                let _ = self.app.emit("section", section);
            }
            Target::Web(url) => {
                self.open_web(app.clone(), &url)?;
                self.remember(&app, name);
            }
            Target::Program(program) => {
                self.hide_music();
                let running = programs::launch(&program)
                    .map_err(|e| format!("No se pudo abrir {}: {e}", app.name))?;
                self.remember(&app, name);
                self.set_open(Open { id: app.id, name: app.name, kind: Kind::Program(running), signing_in: false });
            }
        }
        self.notify("state");
        Ok(())
    }

    fn clear_recents(&self) -> Result<(), String> {
        lock(&self.db).clear_recents().map_err(|e| e.to_string())?;
        self.notify("state");
        Ok(())
    }

    fn try_countdown(&self) {
        self.end_show();
        if self.busy() {
            self.go_home();
        }
        let _ = self.app.emit("section", "countdown");
    }

    fn show_photo(&self, photo: Bytes) {
        let first = {
            let mut shown = lock(&self.shown);
            shown.push(photo);
            shown.len() == 1
        };
        self.notify("state");
        if first && self.busy() {
            self.go_home();
        }
    }

    fn shown(&self) -> Vec<Bytes> {
        lock(&self.shown).clone()
    }

    fn end_show(&self) {
        let shown = std::mem::take(&mut *lock(&self.shown));
        if !shown.is_empty() {
            self.notify("state");
        }
    }

    fn clubs(&self, league: &str) -> Result<Vec<Club>, String> {
        feeds::clubs(league).map_err(|e| {
            tracing::warn!("equipos de {league}: {e}");
            "No se pudieron pedir los equipos. Revisa el internet de la TV".into()
        })
    }

    fn wallpaper(&self) -> Wallpaper {
        let db = lock(&self.db);
        self.wallpaper_of(db.profiles().unwrap_or_default().active, &db.home().unwrap_or_default())
    }

    fn media(&self, action: Media) {
        if let Some(music) = &*lock(&self.music) {
            music.session.media(action);
        }
    }

    fn close_music(&self) {
        self.0.close_music();
    }

    fn sign_in(&self, on: bool) -> Result<(), String> {
        if !on {
            let open = lock(&self.open).take_if(|o| o.signing_in);
            let Some(mut open) = open else { return Ok(()) };
            open.close();
            return self.launch(&open.id, None);
        }
        if !self.native.ready() {
            return Err("Falta un permiso en el equipo: instala ORVIA con el paquete .deb o .rpm".into());
        }
        let front = lock(&self.music).as_ref().filter(|m| m.front).map(|m| m.id.clone());
        let id = lock(&self.open).as_ref().filter(|o| matches!(o.kind, Kind::Web(_))).map(|o| o.id.clone());
        let music = id.is_none();
        let id = id.or(front).ok_or("Abre antes la app")?;
        let app = self.find_app(&id)?;
        let Target::Web(url) = &app.target else { return Err("Esa app no es una página web".into()) };
        let browser = browser::detect().ok_or("Instala Brave para abrir las apps web")?;
        // Dos navegadores no pueden usar el mismo perfil a la vez
        if music {
            self.close_music();
        } else {
            let open = lock(&self.open).take();
            if let Some(mut open) = open {
                open.close();
            }
            self.close_parked();
        }
        let session = Session::open_plain(&browser, &self.dir, self.block_ads(), Some(url), music)
            .map_err(|e| format!("No se pudo abrir {}: {e}", app.name))?;
        self.set_open(Open { id, name: app.name, kind: Kind::Web(session), signing_in: true });
        self.notify("state");
        Ok(())
    }

    fn show_ambient(&self) {
        self.go_home();
        let _ = self.app.emit("section", "ambient");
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
    run(app, move |tv| tv.launch(&id, None)).await?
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

#[tauri::command]
pub async fn wallpaper(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let bytes = run(app, |tv| tv.wallpaper().bytes()).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub fn media(tv: tauri::State<SharedTv>, action: Media) {
    tv.media(action);
}

fn package() -> update::Package {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    match bundle_type() {
        Some(BundleType::Nsis) => update::Package::Setup,
        Some(BundleType::Msi) => update::Package::Msi,
        _ => update::Package::Other,
    }
}

/// Verdadero si ORVIA puede actualizarse sola; si no, se ofrece la descarga.
#[tauri::command]
pub fn can_update() -> bool {
    update::managed(package())
}

fn update_failed(e: std::io::Error) -> String {
    tracing::warn!("actualizar: {e}");
    "No se pudo actualizar. Revisa la conexión y vuelve a intentarlo.".into()
}

/// Instala la versión nueva y reinicia ORVIA.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    #[cfg(not(windows))]
    let install = |tv: SharedTv| {
        update::install().map_err(update_failed)?;
        tv.app.restart()
    };
    #[cfg(windows)]
    let install = |tv: SharedTv| {
        let installer = update::download(package()).map_err(update_failed)?;
        // El instalador cierra ORVIA a la fuerza: antes se guarda y se cierra lo que esté abierto
        tv.close_all();
        installer.run().map_err(update_failed)?;
        tv.app.exit(0);
        Ok(())
    };
    run(app, install).await?
}

#[tauri::command]
pub fn open_download() -> Result<(), String> {
    update::open_download().map_err(|e| format!("No se pudo abrir la descarga: {e}"))
}

#[tauri::command]
pub async fn set_block_ads(app: AppHandle, on: bool) -> Result<(), String> {
    run(app, move |tv| {
        let mut home = lock(&tv.db).home().map_err(|e| e.to_string())?;
        home.block_ads = on;
        tv.save_home(home, None)
    })
    .await?
}

/// Una de las fotos que se están enseñando.
#[tauri::command]
pub async fn shown(app: AppHandle, index: usize) -> Result<tauri::ipc::Response, String> {
    let bytes = run(app, move |tv| lock(&tv.shown).get(index).map(|b| b.to_vec())).await?;
    Ok(tauri::ipc::Response::new(bytes.unwrap_or_default()))
}

#[tauri::command]
pub async fn end_show(app: AppHandle) -> Result<(), String> {
    run(app, |tv| tv.end_show()).await
}

#[tauri::command]
pub async fn clear_recents(app: AppHandle) -> Result<(), String> {
    run(app, |tv| tv.clear_recents()).await?
}

#[tauri::command]
pub async fn use_profile(app: AppHandle, id: u64) -> Result<(), String> {
    run(app, move |tv| tv.edit_profiles(ProfileAction::Use(id))).await?
}

#[tauri::command]
pub async fn news(app: AppHandle, topic: String) -> Result<Vec<Headline>, String> {
    run(app, move |_| feeds::news(&topic).map_err(|e| e.to_string())).await?
}

/// Partidos de cada equipo de una liga, en el mismo orden que `teams`.
#[tauri::command]
pub async fn games(app: AppHandle, league: String, teams: Vec<String>) -> Result<Vec<Vec<Game>>, String> {
    let task = move |_: SharedTv| {
        let all = feeds::games(&league).map_err(|e| e.to_string())?;
        Ok(teams.iter().map(|id| feeds::of_team(&all, id)).collect())
    };
    run(app, task).await?
}
