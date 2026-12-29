//! Accesos web en un navegador instalado, a pantalla completa y con perfil propio.
//! El WebView de Tauri en Linux no reproduce DRM (Netflix y similares); Chrome y Edge sí.
//! Los navegadores basados en Chromium se manejan con el teléfono por su protocolo DevTools.
use crate::{process::{Running, command}, resident::Resident};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, time::timeout};
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// Órdenes del teléfono para la página abierta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
    /// Abre la ventana que se acaba de bloquear.
    Allow,
    /// Volver al inicio de ORVIA; no llega a la página.
    Home,
    Play,
    Click,
    Backspace,
    Move(f64, f64),
    Scroll(f64),
    Text(String),
    VolumeUp,
    VolumeDown,
    Mute,
    /// Solo en el navegador tal cual, donde ORVIA no sabe qué hay en pantalla.
    PageBack,
    CloseTab,
    Escape,
}

/// Lo que se está escuchando, según la propia página (Media Session).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Playing {
    pub title: String,
    pub artist: String,
    pub artwork: String,
    pub playing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    Toggle,
    Pause,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq)]
enum Order {
    Input(Input),
    Media(Media),
    /// Minimiza la ventana sin parar la música, o la devuelve a pantalla completa.
    Hide(bool),
    /// Deja el navegador minimizado y sin página, listo para la siguiente app.
    Park,
    /// Abre otra dirección en un navegador ya abierto.
    Open(String),
    Quit,
}

#[derive(Debug, Clone, Serialize)]
pub struct Browser {
    pub name: &'static str,
    /// Incluye Widevine, que piden Netflix, Disney+ y similares.
    pub drm: bool,
    #[serde(skip)]
    chromium: bool,
    #[serde(skip)]
    launch: Vec<String>,
    /// Carpeta de perfil obligatoria si el navegador está aislado (Flatpak o Snap).
    #[serde(skip)]
    profile: Option<PathBuf>,
}

pub struct Session {
    running: Running,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    profile: PathBuf,
    /// Para abrir más páginas en el mismo navegador.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    browser: Browser,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    resident: Option<Arc<Resident>>,
    orders: Option<mpsc::UnboundedSender<Order>>,
    playing: Arc<Mutex<Option<Playing>>>,
    blocked: Blocked,
    block_ads: bool,
    /// Aparcado y ya minimizado.
    resting: Arc<AtomicBool>,
    /// Hay a la vista una página de inicio de sesión de Google.
    google: Arc<AtomicBool>,
}

/// Última ventana bloqueada y cuándo.
type Blocked = Arc<Mutex<Option<(String, Instant)>>>;
/// Tiempo para abrirla de todos modos desde el teléfono.
const ALLOW: Duration = Duration::from_secs(20);

/// Brave si está instalado; si no, otro compatible, con los que admiten DRM delante.
pub fn detect() -> Option<Browser> {
    candidates().into_iter().next()
}

fn found(name: &'static str, launch: Vec<String>, profile: Option<PathBuf>) -> Browser {
    let chromium = name != "Firefox";
    Browser { name, drm: name != "Chromium", chromium, launch, profile }
}

#[cfg(target_os = "linux")]
fn candidates() -> Vec<Browser> {
    const NATIVE: &[(&str, &str)] = &[
        ("Brave", "brave-browser"),
        ("Brave", "brave"),
        ("Google Chrome", "google-chrome-stable"),
        ("Google Chrome", "google-chrome"),
        ("Microsoft Edge", "microsoft-edge-stable"),
        ("Microsoft Edge", "microsoft-edge"),
    ];
    const FLATPAK: &[(&str, &str)] = &[
        ("Brave", "com.brave.Browser"),
        ("Google Chrome", "com.google.Chrome"),
        ("Microsoft Edge", "com.microsoft.Edge"),
    ];
    const LAST: &[(&str, &str)] =
        &[("Chromium", "chromium"), ("Chromium", "chromium-browser"), ("Firefox", "firefox")];

    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    dirs.push("/snap/bin".into());
    let native = |&(name, bin): &(&'static str, &str)| {
        let file = dirs.iter().map(|d| d.join(bin)).find(|f| f.is_file())?;
        // En Ubuntu, /usr/bin/chromium-browser y firefox pueden ser lanzadores del Snap
        let snap = Path::new("/snap/bin").join(bin.trim_end_matches("-browser"));
        let profile = snap.exists().then(|| {
            home.join("snap").join(bin.trim_end_matches("-browser")).join("common/orvia")
        });
        Some(found(name, vec![file.to_string_lossy().into_owned()], profile))
    };
    let flatpak = |&(name, id): &(&'static str, &str)| {
        let exports =
            [home.join(".local/share/flatpak/exports/bin"), "/var/lib/flatpak/exports/bin".into()];
        exports.iter().any(|d| d.join(id).exists()).then(|| {
            let profile = home.join(".var/app").join(id).join("config/orvia");
            found(name, vec!["flatpak".into(), "run".into(), id.into()], Some(profile))
        })
    };
    let mut all: Vec<_> = NATIVE.iter().filter_map(native).collect();
    all.extend(FLATPAK.iter().filter_map(flatpak));
    all.extend(LAST.iter().filter_map(native));
    all.sort_by_key(|b| b.name != "Brave"); // estable: también el Brave de Flatpak va delante
    all
}

#[cfg(windows)]
fn candidates() -> Vec<Browser> {
    const PATHS: &[(&str, &str)] = &[
        ("Brave", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ("Google Chrome", r"Google\Chrome\Application\chrome.exe"),
        ("Microsoft Edge", r"Microsoft\Edge\Application\msedge.exe"),
        ("Firefox", r"Mozilla Firefox\firefox.exe"),
    ];
    let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    PATHS
        .iter()
        .filter_map(|&(name, path)| {
            let file = roots.iter().map(|r| r.join(path)).find(|f| f.is_file())?;
            Some(found(name, vec![file.to_string_lossy().into_owned()], None))
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn candidates() -> Vec<Browser> {
    ["Brave", "Google Chrome", "Microsoft Edge", "Chromium", "Firefox"]
        .into_iter()
        .filter_map(|name| {
            let (app, bin) = match name {
                "Brave" => ("Brave Browser", "Brave Browser"),
                "Firefox" => ("Firefox", "firefox"),
                other => (other, other),
            };
            let file = PathBuf::from(format!("/Applications/{app}.app/Contents/MacOS/{bin}"));
            file.is_file().then(|| found(name, vec![file.to_string_lossy().into_owned()], None))
        })
        .collect()
}

/// Brave trae desactivado Widevine, que piden Netflix y Spotify. Se activa en el perfil
/// de ORVIA, no en el personal; el propio navegador lo descarga la primera vez.
fn prepare_brave(profile: &Path) -> io::Result<()> {
    let file = profile.join("Local State");
    let mut state: Value =
        fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
    let before = state.clone();
    if !state["brave"].is_object() {
        state["brave"] = json!({});
    }
    state["brave"]["widevine_opted_in"] = true.into();
    // Su aviso de estadísticas ocupa una franja de la TV: se dan por rechazadas
    state["brave"]["p3a"] = json!({ "enabled": false, "notice_acknowledged": true });
    if state != before {
        fs::write(file, state.to_string())?;
    }
    Ok(())
}

/// Cambia las preferencias del perfil, con el navegador cerrado.
fn edit_preferences(profile: &Path, edit: impl FnOnce(&mut Value)) -> io::Result<()> {
    let default = profile.join("Default");
    let file = default.join("Preferences");
    let mut prefs: Value = match fs::read(&file) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e),
    };
    let before = prefs.clone();
    edit(&mut prefs);
    if prefs != before {
        fs::create_dir_all(default)?;
        fs::write(file, prefs.to_string())?;
    }
    Ok(())
}

/// Enciende o apaga los escudos de Brave en todas las páginas. Brave descarta el patrón
/// `*,*`, así que se guarda uno por protocolo.
fn set_shields(profile: &Path, on: bool) -> io::Result<()> {
    edit_preferences(profile, |prefs| for pattern in ["http://*,*", "https://*,*"] {
        if !on {
            prefs["profile"]["content_settings"]["exceptions"]["braveShields"][pattern] = json!({ "setting": 2 });
        } else if let Some(saved) = prefs
            .pointer_mut("/profile/content_settings/exceptions/braveShields")
            .and_then(Value::as_object_mut)
        {
            saved.remove(pattern);
        }
    })
}

/// Con el navegador siempre abierto, cada app debe abrir solo su página (Brave añadiría la anterior,
/// que sonaría a la vez) y cerrarse sin preguntar por sus pestañas.
#[cfg(target_os = "linux")]
fn one_page_at_a_time(profile: &Path) -> io::Result<()> {
    edit_preferences(profile, |prefs| {
        prefs["session"]["restore_on_startup"] = 5.into();
        prefs["brave"]["enable_window_closing_confirm"] = false.into();
    })
}

/// Brave vuelve a abrir las pestañas de la última vez, incluidas las de otras apps: se
/// acumulaban detrás y podían quedarse con el puntero. Los inicios de sesión no se tocan.
fn forget_tabs(profile: &Path) -> io::Result<()> {
    let default = profile.join("Default");
    let sessions = default.join("Sessions");
    if sessions.is_dir() {
        fs::remove_dir_all(sessions)?;
    }
    let file = default.join("Preferences");
    let Ok(bytes) = fs::read(&file) else { return Ok(()) };
    let Ok(mut prefs) = serde_json::from_slice::<Value>(&bytes) else { return Ok(()) };
    if prefs["profile"]["exit_type"].as_str().is_some_and(|exit| exit != "Normal") {
        prefs["profile"]["exit_type"] = "Normal".into();
        fs::write(file, prefs.to_string())?;
    }
    Ok(())
}

/// Memoria libre en MB; `None` si no se sabe.
fn free_memory() -> Option<u64> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    Some(line.trim().trim_end_matches(" kB").parse::<u64>().ok()? / 1024)
}

/// El escritorio deja a ORVIA manejar las ventanas del navegador. Wayland no lo permite, y en
/// macOS está sin probar.
pub fn has_windows() -> bool {
    cfg!(windows)
        || cfg!(target_os = "linux")
            && std::env::var_os("DISPLAY").is_some()
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
}

/// Vale la pena dejar el navegador abierto entre apps.
pub fn can_park() -> bool {
    cfg!(target_os = "linux")
        && has_windows()
        && free_memory().is_some_and(|mb| mb > 1500)
}

/// El equipo necesita la memoria del navegador aparcado.
pub fn short_of_memory() -> bool {
    free_memory().is_some_and(|mb| mb < 600)
}

/// Copia la extensión al perfil si cambió. El manifiesto va al final: marca la copia completa.
fn install_adblock(source: &Path, profile: &Path) -> io::Result<PathBuf> {
    let dir = profile.join("orvia-adblock");
    let manifest = fs::read(source.join("manifest.json"))?;
    if fs::read(dir.join("manifest.json")).is_ok_and(|old| old == manifest) {
        return Ok(dir);
    }
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    for file in fs::read_dir(source)? {
        let file = file?;
        if file.file_name() != "manifest.json" && file.file_type()?.is_file() {
            fs::copy(file.path(), dir.join(file.file_name()))?;
        }
    }
    fs::write(dir.join("manifest.json"), manifest)?;
    Ok(dir)
}

/// Perfil propio: conserva las sesiones iniciadas y no toca el navegador personal.
fn profile_for(browser: &Browser, data_dir: &Path, music: bool) -> io::Result<PathBuf> {
    let folder =
        format!("{}{}", browser.name.to_lowercase().replace(' ', "-"), if music { "-music" } else { "" });
    let profile = browser.profile.clone().unwrap_or_else(|| data_dir.join("browsers")).join(folder);
    fs::create_dir_all(&profile)?;
    #[cfg(target_os = "linux")]
    close_profile(&profile);
    #[cfg(windows)]
    crate::desk::close_profile(&profile, SAVING);
    if browser.name == "Brave" {
        prepare_brave(&profile)?;
    }
    if browser.chromium && let Err(e) = forget_tabs(&profile) {
        tracing::warn!("pestañas anteriores: {e}");
    }
    Ok(profile)
}

/// Orden para abrir el navegador a pantalla completa con ese perfil; falta la dirección.
fn kiosk(browser: &Browser, profile: &Path) -> Command {
    let mut cmd = command(&browser.launch[0]);
    cmd.args(&browser.launch[1..]);
    if !browser.chromium {
        cmd.args(["--new-instance", "--profile"]).arg(profile).arg("--kiosk");
        return cmd;
    }
    cmd.arg(format!("--user-data-dir={}", profile.display())).args([
        "--no-first-run",
        "--no-default-browser-check",
        "--hide-crash-restore-bubble",
        "--kiosk",
        // Avisos del navegador que el teléfono no puede responder
        "--deny-permission-prompts",
    ]);
    // Al entrar sin contraseña el llavero queda cerrado, y Brave la pediría para abrirlo
    if crate::update::tv_mode() {
        cmd.arg("--password-store=basic");
    }
    cmd
}

/// Para que la música siga con su ventana minimizada.
const BACKGROUND: [&str; 2] = ["--disable-background-timer-throttling", "--disable-renderer-backgrounding"];

fn start(browser: &Browser, cmd: Command) -> io::Result<Running> {
    Running::spawn(cmd, (browser.launch[0] == "flatpak").then(|| browser.launch[2].clone()))
}

impl Session {
    /// Abre la página en el navegador tal cual, sin DevTools ni el bloqueador de ORVIA: se maneja con el
    /// ratón y el teclado del sistema. Google no admite iniciar sesión de otro modo, y algunas páginas
    /// no reproducen. Sin `url`, deja el navegador listo y sin ventanas para [`Session::open_url`].
    pub fn open_plain(
        browser: &Browser, data_dir: &Path, block_ads: bool, url: Option<&str>, music: bool,
    ) -> io::Result<Self> {
        let profile = profile_for(browser, data_dir, music)?;
        if browser.name == "Brave" && let Err(e) = set_shields(&profile, block_ads) {
            tracing::warn!("escudos de Brave: {e}");
        }
        #[cfg(target_os = "linux")]
        let resident = Resident::new(profile.clone()).filter(|_| browser.chromium);
        #[cfg(windows)]
        let resident = browser.chromium.then(|| Resident::new(profile.clone()));
        #[cfg(target_os = "macos")]
        let resident = None;
        let mut cmd = kiosk(browser, &profile);
        #[cfg(target_os = "linux")]
        if resident.is_some() {
            if let Err(e) = one_page_at_a_time(&profile) {
                tracing::warn!("preferencias del navegador: {e}");
            }
            cmd.arg("--keep-alive-for-test"); // sigue abierto al cerrar la última ventana
        }
        if music && browser.chromium {
            cmd.args(BACKGROUND);
        }
        match url {
            Some(url) => cmd.arg(url),
            None if cfg!(target_os = "linux") && resident.is_some() => cmd.arg("--no-startup-window"),
            None => return Err(io::ErrorKind::Unsupported.into()),
        };
        let running = start(browser, cmd)?;
        #[cfg(target_os = "linux")]
        if let Some(resident) = resident.as_ref().filter(|_| url.is_some()) {
            resident.expect_window();
        }
        Ok(Self {
            running,
            profile,
            browser: browser.clone(),
            resident,
            orders: None,
            playing: Arc::default(),
            blocked: Blocked::default(),
            block_ads,
            resting: Arc::default(),
            google: Arc::default(),
        })
    }

    /// Debe llamarse dentro de un runtime de Tokio. La música usa un perfil aparte para
    /// poder seguir sonando mientras se abre otra página.
    /// `adblock`: carpeta de la extensión que bloquea anuncios, si está incluida.
    /// `block_ads`: con `false` no se bloquea nada, tampoco lo de Brave ni las ventanas.
    pub fn open(
        browser: &Browser, data_dir: &Path, adblock: Option<&Path>, block_ads: bool, url: &str, music: bool,
    ) -> io::Result<Self> {
        let profile = profile_for(browser, data_dir, music)?;
        let mut cmd = kiosk(browser, &profile);
        let port_file = profile.join("DevToolsActivePort");
        if browser.chromium {
            let _ = fs::remove_file(&port_file);
            cmd.args([
                "--remote-debugging-port=0", // solo escucha en este equipo
                "--disable-features=DisableLoadExtensionCommandLineSwitch",
            ]);
            if browser.name == "Brave" && let Err(e) = set_shields(&profile, block_ads) {
                tracing::warn!("escudos de Brave: {e}");
            }
            if let Some(source) = adblock.filter(|_| block_ads) {
                // Dentro del perfil, donde también la ve un navegador aislado
                match install_adblock(source, &profile) {
                    Ok(dir) => { cmd.arg(format!("--load-extension={}", dir.display())); }
                    Err(e) => tracing::warn!("bloqueador de anuncios: {e}"),
                }
            }
            if music {
                cmd.args(BACKGROUND);
                // Wayland no deja que una app recupere su ventana minimizada; X11 sí
                #[cfg(target_os = "linux")]
                cmd.arg("--ozone-platform=x11");
            }
        }
        cmd.arg(url);
        let running = start(browser, cmd)?;
        let playing = Arc::new(Mutex::new(None));
        let shared = playing.clone();
        let blocked = Blocked::default();
        let popups = blocked.clone();
        let resting = Arc::new(AtomicBool::new(false));
        let rested = resting.clone();
        let google = Arc::new(AtomicBool::new(false));
        let at_google = google.clone();
        let orders = browser.chromium.then(|| {
            let (tx, mut rx) = mpsc::unbounded_channel();
            tokio::spawn(async move {
                let music = music.then_some(shared);
                // Si la conexión se corta con el navegador abierto, se recupera el control
                loop {
                    match drive(&port_file, &mut rx, music.as_ref(), &popups, block_ads, &rested, &at_google).await {
                        Ok(()) => break,
                        Err(e) => tracing::warn!("control del navegador: {e}"),
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    if rx.is_closed() {
                        break;
                    }
                }
            });
            tx
        });
        let browser = browser.clone();
        Ok(Self { running, profile, browser, resident: None, orders, playing, blocked, block_ads, resting, google })
    }

    /// Falso si el navegador no usa DevTools (Firefox): se maneja como un programa.
    pub fn controllable(&self) -> bool {
        self.orders.as_ref().is_some_and(|tx| !tx.is_closed())
    }

    fn order(&self, order: Order) {
        if let Some(tx) = &self.orders {
            let _ = tx.send(order);
        }
    }

    pub fn send(&self, input: Input) {
        self.order(Order::Input(input));
    }

    /// Falso si no hay nada que manejar.
    pub fn media(&self, action: Media) -> bool {
        #[cfg(any(target_os = "linux", windows))]
        if let Some(resident) = &self.resident {
            return resident.media(action);
        }
        self.order(Order::Media(action));
        self.controllable()
    }

    pub fn blocks_ads(&self) -> bool {
        self.block_ads
    }

    /// Cierra la página y deja el navegador listo para [`Session::open_url`]. Falso si no se puede.
    pub fn park(&mut self) -> bool {
        if !self.running.is_alive() {
            return false;
        }
        #[cfg(target_os = "linux")]
        if let Some(resident) = &self.resident {
            // Dos Flatpak no comparten navegador: el segundo no podría pasarle la página al primero
            return self.browser.launch[0] != "flatpak" && resident.rest();
        }
        self.order(Order::Park);
        self.controllable()
    }

    pub fn is_resting(&self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(resident) = &self.resident {
            return resident.is_resting();
        }
        self.resting.load(Ordering::Relaxed)
    }

    /// Google pide iniciar sesión, y aquí lo rechazaría: ver [`Session::open_to_sign_in`].
    pub fn at_google(&self) -> bool {
        self.google.load(Ordering::Relaxed)
    }

    pub fn open_url(&self, url: &str) {
        #[cfg(target_os = "linux")]
        if let Some(resident) = &self.resident {
            let mut cmd = kiosk(&self.browser, &self.profile);
            cmd.args(["--new-window", url]);
            return resident.hand_over(cmd);
        }
        self.order(Order::Open(url.into()));
    }

    pub fn hide(&self, hidden: bool) {
        #[cfg(any(target_os = "linux", windows))]
        if let Some(resident) = &self.resident {
            return resident.hide(hidden);
        }
        self.order(Order::Hide(hidden));
    }

    pub fn playing(&self) -> Option<Playing> {
        #[cfg(any(target_os = "linux", windows))]
        if let Some(resident) = &self.resident {
            return resident.playing();
        }
        self.playing.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Sitio de la ventana recién bloqueada, por si el usuario sí la quería.
    pub fn blocked(&self) -> Option<String> {
        let blocked = self.blocked.lock().unwrap_or_else(|e| e.into_inner());
        blocked.as_ref().filter(|(_, at)| at.elapsed() < ALLOW).map(|(url, _)| host(url).to_owned())
    }

    /// Falso también si el navegador sigue listo, pero alguien cerró la página.
    pub fn is_alive(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(resident) = &self.resident {
            return self.running.is_alive() && (resident.is_resting() || resident.in_use());
        }
        self.running.is_alive()
    }

    /// Pide el cierre ordenado, para no perder sesiones, y si no responde lo fuerza.
    pub fn close(&mut self) {
        self.order(Order::Quit);
        for _ in 0..if self.controllable() { 30 } else { 0 } {
            if !self.is_alive() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // La señal va solo al navegador: si la reciben también sus procesos hijos, terminan antes
        // de guardar las cookies y se pierde la sesión recién iniciada
        #[cfg(target_os = "linux")]
        close_profile(&self.profile);
        #[cfg(windows)]
        crate::desk::close_profile(&self.profile, SAVING);
        #[cfg(target_os = "macos")]
        self.running.ask_to_close(SAVING);
        self.running.close();
    }
}

type Error = Box<dyn std::error::Error + Send + Sync>;

async fn endpoint(port_file: &Path) -> Result<String, Error> {
    for _ in 0..150 {
        if let Ok(text) = fs::read_to_string(port_file)
            && let Some((port, path)) = text.trim().split_once('\n') {
                return Ok(format!("ws://127.0.0.1:{port}{path}"));
            }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err("el navegador no abrió su puerto de control".into())
}

/// Tiempo para que el navegador guarde el perfil al cerrarse, también en un disco lento.
const SAVING: Duration = Duration::from_secs(15);

/// Número de proceso con el que se conoce el navegador a sí mismo. Deja en su perfil un enlace
/// «equipo-pid»; con Flatpak, ese pid es el de dentro del aislamiento: el último de `NSpid`.
#[cfg(target_os = "linux")]
pub(crate) fn inner_pid(profile: &Path) -> Option<String> {
    let lock = fs::read_link(profile.join("SingletonLock")).ok()?;
    Some(lock.to_str()?.rsplit('-').next()?.to_owned())
}

/// Navegador principal, sin sus procesos hijos, que está usando este perfil.
#[cfg(target_os = "linux")]
fn browser_of(profile: &Path) -> Option<libc::pid_t> {
    let inner = inner_pid(profile)?;
    // Chromium reescribe su línea de órdenes y separa los argumentos con espacios, no con ceros
    let ours = format!("--user-data-dir={} ", profile.display());
    fs::read_dir("/proc").ok()?.flatten().find_map(|entry| {
        let pid = entry.file_name().to_str()?.parse::<libc::pid_t>().ok().filter(|pid| *pid > 1)?;
        // El número puede ser ya de otro programa
        let line = fs::read(entry.path().join("cmdline")).ok()?;
        if !format!("{} ", String::from_utf8_lossy(&line).replace('\0', " ")).contains(&ours) {
            return None;
        }
        let status = fs::read_to_string(entry.path().join("status")).ok()?;
        let ids = status.lines().find_map(|l| l.strip_prefix("NSpid:"))?;
        (ids.split_whitespace().last() == Some(inner.as_str())).then_some(pid)
    })
}

/// Cierra el navegador que usa este perfil y espera a que lo guarde. También sirve si ORVIA se
/// cerró de golpe y lo dejó abierto: uno nuevo le pasaría la página y terminaría, y el teléfono
/// se quedaría sin nada que controlar.
#[cfg(target_os = "linux")]
fn close_profile(profile: &Path) {
    for (signal, limit) in [(libc::SIGTERM, SAVING), (libc::SIGKILL, Duration::from_secs(3))] {
        let Some(pid) = browser_of(profile) else { return };
        // SAFETY: solo envía una señal al navegador que ORVIA abrió con este perfil
        unsafe { libc::kill(pid, signal) };
        let start = Instant::now();
        while start.elapsed() < limit {
            // Un proceso terminado y sin recoger ya no tiene `cmdline`
            if fs::read(format!("/proc/{pid}/cmdline")).map_or(true, |line| line.is_empty()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Flecha del puntero, desde la punta. La dibuja el navegador por encima de todo: no depende
/// de la página, así que también se ve sobre ventanas, marcos y video a pantalla completa.
const ARROW: [(f64, f64); 4] = [(0.0, 0.0), (0.0, 34.0), (9.5, 25.0), (24.0, 24.0)];
/// Tiempo sin moverse antes de ocultarlo.
const CURSOR_REST: Duration = Duration::from_secs(4);
/// Una ventana que sigue vacía tras este tiempo se cierra.
const EMPTY: Duration = Duration::from_secs(8);
/// Tiempo sin responder para dar por trabada la página que se está usando.
const HUNG: Duration = Duration::from_secs(20);
const BLANK: &str = "data:text/html,";
/// Página del navegador aparcado: negra, por si llega a verse.
pub const PARKED: &str = "data:text/html,<style>html{background:%23000}</style>";

/// Niveles de zoom del navegador.
const ZOOMS: [f64; 17] = [
    0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0,
];

struct Page {
    size: (f64, f64),
    at: (f64, f64),
    /// Zoom de la página y escala de la pantalla del equipo.
    zoom: f64,
    density: f64,
}

/// Zoom de la página, a partir del ancho de la ventana y del de la página en su propia unidad. La
/// barra de desplazamiento le resta algo a la página: se toma el nivel más cercano.
fn zoom_level(window: f64, page: f64) -> f64 {
    let ratio = window / page;
    let away = |zoom: &f64| (ratio / zoom).ln().abs();
    ZOOMS.into_iter().min_by(|a, b| away(a).total_cmp(&away(b))).filter(|z| away(z) < 0.05).unwrap_or(ratio)
}

impl Page {
    fn calls(&mut self, input: Input) -> Vec<(&'static str, Value)> {
        let key = |key: &str, code: &str, vk: u32, text: &str| {
            let mut down = json!({ "type": "keyDown", "key": key, "code": code,
                "windowsVirtualKeyCode": vk });
            if !text.is_empty() {
                down["text"] = text.into();
            }
            let mut up = down.clone();
            up["type"] = "keyUp".into();
            vec![("Input.dispatchKeyEvent", down), ("Input.dispatchKeyEvent", up)]
        };
        let (x, y) = self.at;
        match input {
            Input::Up => key("ArrowUp", "ArrowUp", 38, ""),
            Input::Down => key("ArrowDown", "ArrowDown", 40, ""),
            Input::Left => key("ArrowLeft", "ArrowLeft", 37, ""),
            Input::Right => key("ArrowRight", "ArrowRight", 39, ""),
            Input::Select => key("Enter", "Enter", 13, "\r"),
            Input::Play => key(" ", "Space", 32, " "),
            Input::Backspace => key("Backspace", "Backspace", 8, ""),
            Input::Back => vec![("Runtime.evaluate", json!({ "expression":
                "document.fullscreenElement ? document.exitFullscreen() : history.back()" }))],
            Input::Text(text) => vec![("Input.insertText", json!({ "text": text }))],
            Input::Move(dx, dy) => {
                let step = |v: f64| if v.is_finite() { v.clamp(-500.0, 500.0) } else { 0.0 };
                self.at.0 = (x + step(dx)).clamp(0.0, self.size.0 - 1.0);
                self.at.1 = (y + step(dy)).clamp(0.0, self.size.1 - 1.0);
                vec![
                    ("Input.dispatchMouseEvent",
                        json!({ "type": "mouseMoved", "x": self.at.0, "y": self.at.1 })),
                    self.cursor(),
                ]
            }
            Input::Click => ["mousePressed", "mouseReleased"]
                .map(|kind| ("Input.dispatchMouseEvent", json!({ "type": kind, "x": x, "y": y,
                    "button": "left", "clickCount": 1 })))
                .into(),
            Input::Scroll(dy) if dy.is_finite() => vec![("Input.dispatchMouseEvent",
                json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": 0,
                    "deltaY": dy.clamp(-2000.0, 2000.0) }))],
            _ => vec![],
        }
    }

    /// El ratón se mide en la unidad de la página, pero este dibujo no cuenta su zoom y cuenta dos
    /// veces la escala de la pantalla: sin corregirlo, la flecha y el ratón no coinciden.
    fn cursor(&self) -> (&'static str, Value) {
        let scale = self.zoom / self.density;
        let quad: Vec<f64> = ARROW
            .iter()
            .flat_map(|(x, y)| [self.at.0 * scale + x / self.density, self.at.1 * scale + y / self.density])
            .collect();
        ("Overlay.highlightQuad", json!({
            "quad": quad,
            "color": { "r": 255, "g": 255, "b": 255, "a": 0.95 },
            "outlineColor": { "r": 0, "g": 0, "b": 0, "a": 0.85 },
        }))
    }
}

/// Una pestaña o ventana del navegador.
#[derive(Default)]
struct Tab {
    session: String,
    target: String,
    /// Falso para anuncios que se abren detrás y páginas precargadas.
    visible: bool,
    url: String,
    /// La abrió otra página y aún no se sabe si es un anuncio, desde este momento.
    suspect: Option<Instant>,
    /// Ventana que la contiene.
    window: Option<Value>,
}

/// La que se ve; si hay varias, la última en abrirse.
fn current(tabs: &[Tab]) -> Option<&str> {
    tabs.iter().rfind(|t| t.visible).or(tabs.last()).map(|t| t.session.as_str())
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("")
}

/// Dominio principal: `www.sitio.com.mx` y `cdn.sitio.com.mx` son el mismo sitio.
fn site(url: &str) -> String {
    let labels: Vec<&str> = host(url).split('.').collect();
    let double = labels.len() > 2
        && labels[labels.len() - 1].len() == 2
        && ["com", "co", "org", "net", "gob", "edu", "ac", "gov"].contains(&labels[labels.len() - 2]);
    labels[labels.len().saturating_sub(if double { 3 } else { 2 })..].join(".")
}

/// Ventanas para iniciar sesión con otra cuenta (Google, Apple, Facebook…).
fn is_login(url: &str) -> bool {
    let host = host(url);
    url.starts_with("https://")
        && (["accounts.google.com", "appleid.apple.com", "login.live.com", "login.microsoftonline.com"]
            .contains(&host)
            || site(url) == "facebook.com")
}

/// Guarda los botones de la página (siguiente, pausa…) para poder pulsarlos desde fuera.
const MEDIA: &str = r#"(() => {
  if (window.__orvia || !navigator.mediaSession) return;
  const ms = navigator.mediaSession, handlers = {}, set = ms.setActionHandler.bind(ms);
  ms.setActionHandler = (name, f) => { handlers[name] = f; return set(name, f); };
  // Spotify reproduce con un elemento que no está en la página: se anotan al empezar a sonar
  const found = new Set(), start = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function (...args) { found.add(this); return start.apply(this, args); };
  const elements = () => [...new Set([...found, ...document.querySelectorAll("audio,video")])]
    .filter((e) => (e.currentSrc || e.srcObject) && !e.muted && !e.ended);
  const playing = () => {
    const all = elements();
    return all.length ? all.some((e) => !e.paused) : ms.playbackState === "playing";
  };
  const press = (name) => {
    if (handlers[name]) handlers[name]({ action: name });
    else elements().at(-1)?.[name]();
  };
  Object.defineProperty(window, "__orvia", { value: {
    now() {
      const m = ms.metadata;
      if (!m) return null;
      const art = [...m.artwork].pop()?.src || "";
      return { title: m.title, artist: m.artist, artwork: art, playing: playing() };
    },
    act(name) {
      const before = playing();
      if (name === "toggle") name = before ? "pause" : "play";
      if (name !== "pause" && name !== "play") return handlers[name]?.({ action: name });
      if ((name === "play") === before) return;
      press(name);
      // Si la página no hizo caso, se actúa sobre su botón o sobre el propio audio
      setTimeout(() => {
        if (playing() !== before) return;
        const button = document.querySelector('[data-testid="control-button-playpause"]');
        if (button) button.click();
        else if (name === "pause") elements().forEach((e) => e.pause());
        else elements().at(-1)?.play();
      }, 600);
    },
  } });
})()"#;

/// Una conexión con el navegador: numera las llamadas y sabe a qué pestaña van.
struct Link<S> {
    out: S,
    id: u64,
}

impl<S: SinkExt<Message> + Unpin> Link<S>
where
    S::Error: std::error::Error + Send + Sync + 'static,
{
    async fn call(&mut self, tab: Option<&str>, method: &str, params: Value) -> Result<u64, Error> {
        self.id += 1;
        let mut call = json!({ "id": self.id, "method": method, "params": params });
        if let Some(tab) = tab {
            call["sessionId"] = tab.into();
        }
        self.out.send(Message::text(call.to_string())).await?;
        Ok(self.id)
    }

    /// Cambia el estado de la ventana. DevTools exige pasar por «normal» entre los demás.
    async fn window(&mut self, tab: &Tab, state: &str) -> Result<(), Error> {
        if let Some(id) = &tab.window {
            for state in ["normal", state] {
                let params = json!({ "windowId": id, "bounds": { "windowState": state } });
                self.call(None, "Browser.setWindowBounds", params).await?;
            }
        }
        Ok(())
    }

    /// Mueve el puntero lo acumulado. Devuelve la llamada que avisa de que ya se dibujó.
    async fn moves(
        &mut self, tab: Option<&str>, page: &mut Page, pending: &mut (f64, f64),
    ) -> Result<Option<u64>, Error> {
        let (dx, dy) = std::mem::take(pending);
        if (dx, dy) == (0.0, 0.0) {
            return Ok(None);
        }
        let mut last = None;
        for (method, params) in page.calls(Input::Move(dx, dy)) {
            last = Some(self.call(tab, method, params).await?);
        }
        Ok(last)
    }
}

/// `music`: dónde dejar lo que suena; solo se vigila en las apps de música.
async fn drive(
    port_file: &Path,
    rx: &mut mpsc::UnboundedReceiver<Order>,
    music: Option<&Arc<Mutex<Option<Playing>>>>,
    blocked: &Blocked,
    block_ads: bool,
    resting: &AtomicBool,
    google: &AtomicBool,
) -> Result<(), Error> {
    let url = endpoint(port_file).await?;
    let (socket, _) = timeout(Duration::from_secs(10), connect_async(url)).await??;
    let (out, mut incoming) = socket.split();
    let mut link = Link { out, id: 0 };
    let attach = json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true });
    link.call(None, "Target.setAutoAttach", attach).await?;
    // Las descargas abrirían ventanas que el teléfono no puede manejar
    link.call(None, "Browser.setDownloadBehavior", json!({ "behavior": "deny" })).await?;

    let mut tabs: Vec<Tab> = Vec::new();
    // Preguntas de visibilidad sin responder: id de la llamada, pestaña y momento
    let mut asked: Vec<(u64, String, Instant)> = Vec::new();
    // Aviso de la página (confirmar, escribir…) que la bloquea hasta responderlo
    let mut dialog: Option<String> = None;
    let mut moved: Option<Instant> = None;
    let mut used = Instant::now();
    // Página trabada que se está recuperando: pestaña y dirección
    let mut revive: Option<(String, String)> = None;
    // Un movimiento a la vez: los que llegan mientras tanto se suman, sin formar cola
    let (mut moving, mut pending) = (None, (0.0, 0.0));
    let mut page = Page { size: (1280.0, 720.0), at: (640.0, 360.0), zoom: 1.0, density: 1.0 };
    // Ancho de la ventana a la vista, y la pregunta en curso
    let (mut ask_width, mut width) = (0, None);
    // Preguntas por la ventana de cada pestaña: id de la llamada y pestaña
    let mut ask_windows: Vec<(u64, String)> = Vec::new();
    let (mut ask_media, mut ask_size) = (0, 0);
    // Aparcado, y a la espera de borrar del historial la app anterior
    let (mut parked, mut fresh) = (false, false);
    // El gestor de ventanas puede perder la orden de pantalla completa si aún está recuperando la
    // ventana: se comprueba hasta que la cumple. Pregunta en curso y desde cuándo se insiste
    let mut enlarge: Option<(u64, Instant)> = None;
    let mut check = tokio::time::interval(Duration::from_millis(150));
    let mut clock = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            // Lo enviado antes de que haya página espera en la cola
            order = rx.recv(), if !tabs.is_empty() => {
                let Some(order) = order else { return Ok(()) };
                let Some(tab) = current(&tabs).map(str::to_owned) else { continue };
                let tab = Some(tab.as_str());
                match order {
                    Order::Quit => { link.call(None, "Browser.close", json!({})).await?; }
                    Order::Input(input) => {
                        used = Instant::now();
                        if dialog.as_deref() == tab {
                            let accept = match input {
                                Input::Select | Input::Click => true,
                                Input::Back => false,
                                _ => continue,
                            };
                            let params = json!({ "accept": accept });
                            link.call(tab, "Page.handleJavaScriptDialog", params).await?;
                            continue;
                        }
                        if let Input::Move(dx, dy) = input {
                            moved = Some(used);
                            pending = (pending.0 + dx, pending.1 + dy);
                            if moving.is_none() {
                                moving = link.moves(tab, &mut page, &mut pending).await?;
                            }
                            continue;
                        }
                        // Un clic va donde quedó el puntero
                        link.moves(tab, &mut page, &mut pending).await?;
                        match input {
                            Input::Allow => {
                                let url = blocked.lock().unwrap_or_else(|e| e.into_inner()).take();
                                if let Some((url, _)) = url {
                                    link.call(tab, "Page.navigate", json!({ "url": url })).await?;
                                }
                                continue;
                            }
                            // En una ventana recién abierta no hay a dónde volver: se cierra
                            Input::Back if tabs.len() > 1 => {
                                let params = json!({ "expression": "document.fullscreenElement ? \
                                    document.exitFullscreen() : history.length > 1 ? history.back() : close()" });
                                link.call(tab, "Runtime.evaluate", params).await?;
                                continue;
                            }
                            _ => {}
                        }
                        for (method, params) in page.calls(input) {
                            link.call(tab, method, params).await?;
                        }
                    }
                    Order::Media(action) => {
                        let name = match action {
                            Media::Toggle => "toggle",
                            Media::Pause => "pause",
                            Media::Next => "nexttrack",
                            Media::Previous => "previoustrack",
                        };
                        let expression = format!("window.__orvia?.act('{name}')");
                        let params = json!({ "expression": expression, "userGesture": true });
                        link.call(tab, "Runtime.evaluate", params).await?;
                    }
                    Order::Hide(hidden) => if let Some(tab) = tabs.iter().find(|t| Some(t.session.as_str()) == tab) {
                        link.window(tab, if hidden { "minimized" } else { "fullscreen" }).await?;
                        enlarge = None;
                        if !hidden {
                            link.call(Some(&tab.session), "Page.bringToFront", json!({})).await?;
                            enlarge = Some((0, Instant::now()));
                        }
                    }
                    Order::Park | Order::Open(_) => {
                        // Se conserva la primera pestaña; las que abrió la página se cierran
                        for tab in tabs.drain(1..) {
                            link.call(None, "Target.closeTarget", json!({ "targetId": tab.target })).await?;
                        }
                        let tab = &mut tabs[0];
                        tab.suspect = None;
                        (dialog, revive, moved, pending) = (None, None, None, (0.0, 0.0));
                        asked.clear();
                        enlarge = None;
                        blocked.lock().unwrap_or_else(|e| e.into_inner()).take();
                        used = Instant::now();
                        let session = tab.session.clone();
                        link.call(Some(&session), "Overlay.hideHighlight", json!({})).await?;
                        if let Order::Open(url) = order {
                            (parked, fresh) = (false, true);
                            resting.store(false, Ordering::Relaxed);
                            link.call(Some(&session), "Page.navigate", json!({ "url": url })).await?;
                            link.window(tab, "fullscreen").await?;
                            link.call(Some(&session), "Page.bringToFront", json!({})).await?;
                            enlarge = Some((0, Instant::now()));
                        } else {
                            parked = true;
                            link.call(Some(&session), "Page.navigate", json!({ "url": PARKED })).await?;
                            // Recién abierto aún no se sabe cuál es la ventana: se minimiza al saberlo
                            if tab.window.is_some() {
                                link.window(tab, "minimized").await?;
                                resting.store(true, Ordering::Relaxed);
                            }
                        }
                    }
                }
            }
            _ = check.tick(), if enlarge.is_some() && !tabs.is_empty() => {
                let front = current(&tabs).map(str::to_owned);
                if let Some((ask, _)) = &mut enlarge {
                    *ask = link.call(front.as_deref(), "Browser.getWindowForTarget", json!({})).await?;
                }
            }
            _ = clock.tick(), if !tabs.is_empty() && !parked => {
                // «Atrás» no debe llevar a la app anterior
                if fresh && tabs[0].url != PARKED && !tabs[0].url.is_empty() {
                    fresh = false;
                    link.call(Some(&tabs[0].session), "Page.resetNavigationHistory", json!({})).await?;
                }
                google.store(tabs.iter().any(|t| host(&t.url) == "accounts.google.com"), Ordering::Relaxed);
                asked.retain(|(_, s, _)| tabs.iter().any(|t| t.session == *s));
                let front = current(&tabs).map(str::to_owned);
                for tab in &tabs {
                    // Una ventana vacía que no llega a cargar nada
                    if tab.suspect.is_some_and(|at| at.elapsed() > EMPTY) && host(&tab.url).is_empty() {
                        link.call(None, "Target.closeTarget", json!({ "targetId": tab.target })).await?;
                    }
                    let Some((_, _, since)) = asked.iter_mut().find(|(_, s, _)| *s == tab.session) else {
                        let params = json!({ "expression": "document.visibilityState", "returnByValue": true });
                        let id = link.call(Some(&tab.session), "Runtime.evaluate", params).await?;
                        asked.push((id, tab.session.clone(), Instant::now()));
                        continue;
                    };
                    // La página que se está usando dejó de responder. Recargarla no basta: hay que
                    // sacarla de su proceso, y por eso pasa antes por una página vacía
                    if front.as_deref() == Some(&tab.session)
                        && dialog.is_none()
                        && since.elapsed() > HUNG
                        && used.elapsed() < HUNG / 2
                    {
                        tracing::warn!("página trabada: se recarga");
                        *since = Instant::now();
                        link.call(Some(&tab.session), "Page.navigate", json!({ "url": BLANK })).await?;
                        revive = Some((tab.session.clone(), tab.url.clone()));
                    }
                }
                // El aviso de una ventana que ya no se ve no debe quedarse con el control
                if let Some(owner) = dialog.take_if(|owner| front.as_ref() != Some(owner)) {
                    link.call(Some(&owner), "Page.handleJavaScriptDialog", json!({ "accept": false })).await?;
                }
                // Una respuesta perdida no detiene el puntero
                moving = link.moves(front.as_deref(), &mut page, &mut pending).await?;
                ask_width = link.call(front.as_deref(), "Browser.getWindowForTarget", json!({})).await?;
                ask_size = link.call(front.as_deref(), "Page.getLayoutMetrics", json!({})).await?;
                if music.is_some() {
                    let params = json!({ "expression": "window.__orvia?.now()", "returnByValue": true });
                    ask_media = link.call(front.as_deref(), "Runtime.evaluate", params).await?;
                }
                if moved.is_some_and(|at| at.elapsed() > CURSOR_REST) {
                    moved = None;
                    for tab in &tabs {
                        link.call(Some(&tab.session), "Overlay.hideHighlight", json!({})).await?;
                    }
                }
            }
            message = incoming.next() => {
                let text = match message {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Close(_))) | None => return Err("se cerró la conexión".into()),
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return Err(e.into()),
                };
                let event: Value = serde_json::from_str(&text)?;
                let params = &event["params"];
                // Los eventos de una página traen su sesión fuera de `params`
                let from = event["sessionId"].as_str();
                match event["method"].as_str() {
                    Some("Target.attachedToTarget") => {
                        let info = &params["targetInfo"];
                        let Some(s) = params["sessionId"].as_str() else { continue };
                        if info["type"] == "page" {
                            let text = |key: &str| info[key].as_str().unwrap_or("").to_owned();
                            tabs.push(Tab {
                                session: s.into(),
                                target: text("targetId"),
                                visible: false,
                                url: text("url"),
                                suspect: (block_ads && !tabs.is_empty()).then(Instant::now),
                                window: None,
                            });
                            for domain in ["Page.enable", "DOM.enable", "Overlay.enable", "Inspector.enable"] {
                                link.call(Some(s), domain, json!({})).await?;
                            }
                            // El selector de archivos es una ventana del sistema que lo bloquea todo
                            let on = json!({ "enabled": true });
                            link.call(Some(s), "Page.setInterceptFileChooserDialog", on).await?;
                            if music.is_some() {
                                let script = json!({ "source": MEDIA });
                                link.call(Some(s), "Page.addScriptToEvaluateOnNewDocument", script).await?;
                                // La página ya empezó sin el script: se recarga una vez
                                let reload = json!({ "expression": "window.__orvia || location.reload()" });
                                link.call(Some(s), "Runtime.evaluate", reload).await?;
                            }
                            let ask = link.call(Some(s), "Browser.getWindowForTarget", json!({})).await?;
                            ask_windows.push((ask, s.into()));
                        }
                        // Lo que abre una página se queda congelado hasta darle paso
                        link.call(Some(s), "Runtime.runIfWaitingForDebugger", json!({})).await?;
                    }
                    Some("Target.detachedFromTarget") => if let Some(s) = params["sessionId"].as_str() {
                        tabs.retain(|t| t.session != s);
                        dialog = dialog.filter(|d| d != s);
                    },
                    Some("Page.frameNavigated") if params["frame"]["parentId"].is_null() => {
                        let frame = &params["frame"];
                        let url = frame["unreachableUrl"].as_str().or(frame["url"].as_str()).unwrap_or("");
                        let Some(i) = tabs.iter().position(|t| Some(t.session.as_str()) == from) else { continue };
                        if url == BLANK && let Some((s, url)) = revive.take() {
                            asked.retain(|(_, asked, _)| *asked != s);
                            link.call(Some(&s), "Page.navigate", json!({ "url": url })).await?;
                            continue;
                        }
                        tabs[i].url = url.into();
                        if tabs[i].suspect.is_none() || url == "about:blank" {
                            continue;
                        }
                        if is_login(url) {
                            tabs[i].suspect = None;
                        } else if !tabs.iter().enumerate().any(|(n, t)| n != i && site(&t.url) == site(url)) {
                            // Otro sitio que se abre solo es casi siempre un anuncio
                            let close = json!({ "targetId": tabs[i].target });
                            link.call(None, "Target.closeTarget", close).await?;
                            if !host(url).is_empty() {
                                *blocked.lock().unwrap_or_else(|e| e.into_inner()) =
                                    Some((url.into(), Instant::now()));
                            }
                        }
                    }
                    // Falta de memoria o fallo de la página: vuelve sola
                    Some("Inspector.targetCrashed") => {
                        tracing::warn!("la página se cerró por un fallo: se recarga");
                        link.call(from, "Page.reload", json!({})).await?;
                    }
                    Some("Page.javascriptDialogOpening") => {
                        let notice = ["alert", "beforeunload"].iter().any(|t| params["type"] == *t);
                        if notice || from != current(&tabs) {
                            let params = json!({ "accept": notice });
                            link.call(from, "Page.handleJavaScriptDialog", params).await?;
                        } else {
                            dialog = from.map(str::to_owned);
                        }
                    }
                    Some("Page.javascriptDialogClosed") => {
                        dialog = dialog.filter(|d| Some(d.as_str()) != from);
                    }
                    _ => {}
                }
                let Some(id) = event["id"].as_u64() else { continue };
                let value = &event["result"]["result"]["value"];
                if Some(id) == moving {
                    let tab = current(&tabs).map(str::to_owned);
                    moving = link.moves(tab.as_deref(), &mut page, &mut pending).await?;
                } else if let Some(i) = ask_windows.iter().position(|(ask, _)| id == *ask) {
                    let (_, session) = ask_windows.swap_remove(i);
                    if let Some(tab) = tabs.iter_mut().find(|t| t.session == session) {
                        tab.window = event["result"].get("windowId").cloned();
                        if parked {
                            link.window(tab, "minimized").await?;
                            resting.store(true, Ordering::Relaxed);
                        }
                    }
                } else if let Some((ask, since)) = enlarge && id == ask {
                    let result = &event["result"];
                    if result["bounds"]["windowState"] == "fullscreen" || since.elapsed() > Duration::from_secs(6) {
                        enlarge = None;
                    } else if let Some(window) = result.get("windowId") {
                        let params = json!({ "windowId": window, "bounds": { "windowState": "fullscreen" } });
                        link.call(None, "Browser.setWindowBounds", params).await?;
                    }
                } else if id == ask_width {
                    width = event["result"]["bounds"]["width"].as_f64().filter(|w| *w >= 1.0);
                } else if id == ask_media {
                    if let Some(music) = music {
                        *music.lock().unwrap_or_else(|e| e.into_inner()) =
                            serde_json::from_value(value.clone()).ok();
                    }
                } else if id == ask_size {
                    let view = &event["result"]["cssVisualViewport"];
                    if let (Some(w), Some(h)) = (view["clientWidth"].as_f64(), view["clientHeight"].as_f64())
                        && w >= 1.0 && h >= 1.0 {
                            page.size = (w, h);
                            page.zoom = width.map_or(1.0, |width| zoom_level(width, w));
                            let real = event["result"]["visualViewport"]["clientWidth"].as_f64();
                            page.density = real.map_or(1.0, |real| (real / w / page.zoom).clamp(0.5, 5.0));
                        }
                } else if let Some(i) = asked.iter().position(|(ask, ..)| id == *ask) {
                    let (_, session, _) = asked.swap_remove(i);
                    if let Some(tab) = tabs.iter_mut().find(|t| t.session == session) {
                        tab.visible = value == "visible";
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ORVIA_TEST_BROWSER=/ruta/a/chromium cargo test -p orvia-system -- --ignored
    #[cfg(unix)]
    #[ignore = "abre un Chromium real"]
    #[tokio::test(flavor = "multi_thread")]
    async fn drives_a_real_browser() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let bin = std::env::var("ORVIA_TEST_BROWSER").expect("falta ORVIA_TEST_BROWSER");
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        let (tx, mut seen) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = server.accept().await {
                let mut buf = vec![0; 4096];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_owned();
                let _ = tx.send(line);
                let body = "<body style='margin:0;height:100vh'><input id=i autofocus><script>
                    const say=t=>fetch('/'+(opener?'otra-':'')+t);
                    onkeydown=e=>{ if(e.key==='ArrowRight') open('/ventana'); if(e.key!=='Unidentified') say('key-'+e.key) };
                    onclick=e=>say('click-'+e.clientX+'-'+e.clientY);
                    i.oninput=()=>say('text-'+i.value);
                    const ms=navigator.mediaSession;
                    ms.metadata=new MediaMetadata({title:'Tema',artist:'Grupo',artwork:[{src:location.origin+'/a.jpg'}]});
                    ms.setActionHandler('nexttrack',()=>{ say('siguiente'); ms.playbackState='playing' });
                    i.focus(); if (window.__orvia) setTimeout(()=>say('ready'),500)</script>";
                let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\
                    Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
            }
        });
        let dir = std::env::temp_dir().join(format!("orvia-browser-{}", std::process::id()));
        let args = ["--headless=new", "--no-sandbox", "--window-size=1280,720"];
        let launch = std::iter::once(bin).chain(args.map(String::from)).collect();
        let mut session = Session::open(&found("Chromium", launch, None), &dir, None, true, &url, true).unwrap();
        let mut wait = async |text: &str| {
            timeout(Duration::from_secs(20), async {
                while !seen.recv().await.unwrap().contains(text) {}
            }).await.unwrap_or_else(|_| panic!("no llegó {text}"));
        };
        wait("/ready").await;
        assert!(session.controllable());
        session.send(Input::Text("hola".into()));
        wait("/text-hola").await;
        session.send(Input::Down);
        wait("/key-ArrowDown").await;
        session.send(Input::Move(-40.0, 40.0));
        session.send(Input::Click);
        wait("/click-600-400").await;
        session.media(Media::Next);
        wait("/siguiente").await;
        for _ in 0..50 {
            if session.playing().is_some_and(|p| p.playing) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let playing = session.playing().unwrap();
        assert_eq!((playing.title.as_str(), playing.artist.as_str()), ("Tema", "Grupo"));
        assert!(playing.playing && playing.artwork.ends_with("/a.jpg"));
        // Una ventana nueva carga, recibe el puntero y se cierra con Atrás
        session.send(Input::Right);
        wait("/ventana").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        session.send(Input::Click);
        wait("/otra-click").await;
        session.send(Input::Back);
        tokio::time::sleep(Duration::from_secs(2)).await;
        session.send(Input::Down);
        wait("/key-ArrowDown").await;
        tokio::task::spawn_blocking(move || {
            session.close();
            assert!(!session.is_alive());
        }).await.unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    /// Una sesión recién iniciada sigue ahí al volver a abrir, sin esperar a que el navegador
    /// guarde por su cuenta.
    #[cfg(unix)]
    #[ignore = "abre un Chromium real"]
    #[tokio::test(flavor = "multi_thread")]
    async fn keeps_a_fresh_sign_in() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let bin = std::env::var("ORVIA_TEST_BROWSER").expect("falta ORVIA_TEST_BROWSER");
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        let (tx, mut seen) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = server.accept().await {
                let mut buf = vec![0; 4096];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                if request.starts_with("GET / ") {
                    let _ = tx.send(request.contains("sesion=1"));
                }
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\
                    Set-Cookie: sesion=1; Max-Age=999999; HttpOnly\r\nContent-Length: 4\r\nConnection: close\r\n\r\nhola").await;
            }
        });
        let dir = std::env::temp_dir().join(format!("orvia-signin-{}", std::process::id()));
        let args = ["--headless=new", "--no-sandbox"];
        let launch = std::iter::once(bin).chain(args.map(String::from)).collect();
        let browser = found("Chromium", launch, None);
        for signed_in in [false, true] {
            let mut session = Session::open_plain(&browser, &dir, true, Some(&url), false).unwrap();
            let sent = timeout(Duration::from_secs(20), seen.recv()).await.unwrap().unwrap();
            assert_eq!(sent, signed_in);
            tokio::time::sleep(Duration::from_secs(1)).await;
            tokio::task::spawn_blocking(move || session.close()).await.unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// Con el navegador instalado, a la vista y dos veces seguidas: la cookie recién recibida sigue ahí,
    /// y la música se maneja y se esconde sin tocar la página. `cargo test windows_ -- --ignored`.
    #[cfg(windows)]
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "necesita un navegador y un escritorio"]
    async fn windows_keeps_the_session_and_controls_the_music() {
        const PAGE: &str = "<!doctype html><title>Cancion - prueba</title><audio loop></audio><script>
            const n = 8000 * 20, b = new DataView(new ArrayBuffer(44 + n));
            const s = (o, t) => [...t].forEach((c, i) => b.setUint8(o + i, c.charCodeAt(0)));
            s(0, 'RIFF'); b.setUint32(4, 36 + n, true); s(8, 'WAVEfmt '); b.setUint32(16, 16, true);
            b.setUint16(20, 1, true); b.setUint16(22, 1, true); b.setUint32(24, 8000, true);
            b.setUint32(28, 8000, true); b.setUint16(32, 1, true); b.setUint16(34, 8, true);
            s(36, 'data'); b.setUint32(40, n, true);
            for (let i = 0; i < n; i++) b.setUint8(44 + i, 128 + 60 * Math.sin(i / 3));
            const a = document.querySelector('audio');
            a.src = URL.createObjectURL(new Blob([b.buffer], { type: 'audio/wav' }));
            navigator.mediaSession.metadata = new MediaMetadata({ title: 'Cancion', artist: 'Artista' });
            a.play();
        </script>";
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (tx, mut seen) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = vec![0; 8192];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                if request.starts_with("GET / ") {
                    let _ = tx.send(request.contains("sesion=1"));
                }
                let page = if request.starts_with("GET /otra") { PAGE.replace("Cancion", "Ajena") } else { PAGE.into() };
                let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\
                    Set-Cookie: sesion=1; Max-Age=999999; HttpOnly\r\nContent-Length: {}\r\n\
                    Connection: close\r\n\r\n{page}", page.len()).as_bytes()).await;
            }
        });
        let dir = std::env::temp_dir().join(format!("orvia-windows-{}", std::process::id()));
        let mut browser = detect().expect("no hay navegador");
        browser.launch.push("--autoplay-policy=no-user-gesture-required".into());
        println!("navegador: {}", browser.name);
        let until = async |session: &Session, wanted: Option<bool>| {
            for _ in 0..60 {
                if session.playing().map(|p| p.playing) == wanted {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            panic!("se esperaba {wanted:?}: {:?}, reproductores {:?}", session.playing(), crate::desk::players());
        };
        for signed_in in [false, true] {
            let mut session = Session::open_plain(&browser, &dir, true, Some(&url), true).unwrap();
            let sent = timeout(Duration::from_secs(60), seen.recv()).await.unwrap().unwrap();
            assert_eq!(sent, signed_in);
            until(&session, Some(true)).await;
            println!("reproductores: {:?}", crate::desk::players());
            assert_eq!(session.playing().unwrap().title, "Cancion");
            session.hide(true);
            assert!(session.media(Media::Pause));
            until(&session, Some(false)).await;
            assert!(session.media(Media::Toggle));
            until(&session, Some(true)).await;
            session.hide(false);
            assert!(session.is_alive());
            let start = Instant::now();
            let ended = tokio::task::spawn_blocking(move || {
                session.close();
                !session.is_alive()
            });
            assert!(ended.await.unwrap());
            println!("cerrado en {:?}", start.elapsed());
            assert!(start.elapsed() < SAVING, "hubo que forzar el cierre");
        }
        // Con otro perfil sonando a la vez, cada uno maneja lo suyo
        let other_dir = dir.with_extension("otra");
        let other_url = format!("{url}otra");
        let mut other = Session::open_plain(&browser, &other_dir, true, Some(&other_url), true).unwrap();
        until(&other, Some(true)).await;
        let mut own = Session::open_plain(&browser, &dir, true, Some(&url), true).unwrap();
        until(&own, Some(true)).await;
        println!("reproductores: {:?}", crate::desk::players());
        assert_eq!(own.playing().unwrap().title, "Cancion");
        assert_eq!(other.playing().unwrap().title, "Ajena");
        assert!(own.media(Media::Pause));
        until(&own, Some(false)).await;
        assert!(other.playing().unwrap().playing);
        tokio::task::spawn_blocking(move || {
            own.close();
            other.close();
        })
        .await
        .unwrap();
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(other_dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn closes_only_its_own_leftover() {
        let dir = std::env::temp_dir().join(format!("orvia-leftover-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let own = dir.display().to_string();
        for (args, closed) in [
            (vec![format!("--user-data-dir={own}/otro")], false),
            (vec![format!("--user-data-dir={own}-music --kiosk")], false),
            (vec![format!("--user-data-dir={own}")], true),
            (vec![format!("brave --user-data-dir={own} --kiosk")], true),
        ] {
            let mut browser = std::process::Command::new("sh")
                .args(["-c", "read x", "sh"])
                .args(args)
                .stdin(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            // Espera a que el proceso ya sea `sh`
            std::thread::sleep(Duration::from_millis(200));
            let lock = dir.join("SingletonLock");
            let _ = fs::remove_file(&lock);
            std::os::unix::fs::symlink(format!("mi-equipo-{}", browser.id()), &lock).unwrap();
            close_profile(&dir);
            assert_eq!(browser.try_wait().unwrap().is_some(), closed);
            let _ = browser.kill();
            let _ = browser.wait();
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn forgets_old_tabs_only() {
        let dir = std::env::temp_dir().join(format!("orvia-tabs-{}", std::process::id()));
        let default = dir.join("Default");
        forget_tabs(&dir).unwrap(); // perfil nuevo
        fs::create_dir_all(default.join("Sessions")).unwrap();
        fs::write(default.join("Cookies"), "x").unwrap();
        fs::write(default.join("Preferences"), r#"{"a":1,"profile":{"exit_type":"Crashed"}}"#).unwrap();
        forget_tabs(&dir).unwrap();
        assert!(default.join("Cookies").exists() && !default.join("Sessions").exists());
        let prefs: Value = serde_json::from_slice(&fs::read(default.join("Preferences")).unwrap()).unwrap();
        assert_eq!(prefs, json!({ "a": 1, "profile": { "exit_type": "Normal" } }));
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn opens_one_page_at_a_time() {
        let dir = std::env::temp_dir().join(format!("orvia-one-page-{}", std::process::id()));
        fs::create_dir_all(dir.join("Default")).unwrap();
        fs::write(dir.join("Default/Preferences"), r#"{"a":1,"brave":{"b":2}}"#).unwrap();
        one_page_at_a_time(&dir).unwrap();
        let prefs: Value = serde_json::from_slice(&fs::read(dir.join("Default/Preferences")).unwrap()).unwrap();
        assert_eq!(prefs, json!({
            "a": 1, "brave": { "b": 2, "enable_window_closing_confirm": false }, "session": { "restore_on_startup": 5 }
        }));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shields_can_be_turned_off_and_on() {
        let dir = std::env::temp_dir().join(format!("orvia-shields-{}", std::process::id()));
        let file = dir.join("Default/Preferences");
        let read = || serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap();
        set_shields(&dir, true).unwrap(); // perfil nuevo: ya vienen encendidos
        assert!(!file.exists());
        set_shields(&dir, false).unwrap();
        let off = json!({ "http://*,*": { "setting": 2 }, "https://*,*": { "setting": 2 } });
        assert_eq!(read()["profile"]["content_settings"]["exceptions"]["braveShields"], off);
        fs::write(&file, json!({ "a": 1, "profile": { "content_settings": { "exceptions": {
            "braveShields": { "http://*,*": { "setting": 2 }, "https://x.com,*": { "setting": 1 } } } } } }).to_string()).unwrap();
        set_shields(&dir, true).unwrap();
        assert_eq!(read(), json!({ "a": 1, "profile": { "content_settings": { "exceptions": {
            "braveShields": { "https://x.com,*": { "setting": 1 } } } } } }));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn widevine_keeps_other_settings() {
        let dir = std::env::temp_dir().join(format!("orvia-widevine-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Local State"), r#"{"brave":{"x":1},"y":2}"#).unwrap();
        prepare_brave(&dir).unwrap();
        let state: Value = serde_json::from_slice(&fs::read(dir.join("Local State")).unwrap()).unwrap();
        assert_eq!(state, json!({ "y": 2, "brave": { "x": 1, "widevine_opted_in": true,
            "p3a": { "enabled": false, "notice_acknowledged": true } } }));
        fs::remove_dir_all(dir).unwrap();
    }

    /// Medidas tomadas con Brave 1.101 a 1366x768: la flecha debe caer donde está el ratón.
    #[test]
    fn draws_the_arrow_where_the_mouse_is() {
        for (window, page, real, zoom, density) in [
            (1366.0, 1351.0, 1351.0, 1.0, 1.0),
            (1366.0, 1080.8, 1351.0, 1.25, 1.0),
            (1366.0, 1688.75, 1351.0, 0.8, 1.0),
            (1093.0, 1078.4, 1348.0, 1.0, 1.25),
            (911.0, 716.8, 1344.0, 1.25, 1.5),
        ] {
            let level = zoom_level(window, page);
            assert!((level - zoom).abs() < 0.001, "{level} en vez de {zoom}");
            let found = real / page / level;
            assert!((found - density).abs() < 0.002, "{found} en vez de {density}");
            let (_, cursor) = Page { size: (page, 500.0), at: (600.0, 400.0), zoom: level, density: found }.cursor();
            // El dibujo se amplía por la escala al cuadrado
            let drawn = cursor["quad"][0].as_f64().unwrap() * density * density;
            assert!((drawn - 600.0 * zoom * density).abs() < 3.0, "{drawn}");
        }
    }

    #[test]
    fn follows_the_visible_tab() {
        let tab = |session: &str, visible| Tab { session: session.into(), visible, ..Tab::default() };
        assert_eq!(current(&[]), None);
        assert_eq!(current(&[tab("a", false)]), Some("a"));
        // Un anuncio abierto detrás no se queda con el puntero
        assert_eq!(current(&[tab("a", true), tab("anuncio", false)]), Some("a"));
        assert_eq!(current(&[tab("a", false), tab("nueva", true)]), Some("nueva"));
    }

    #[test]
    fn tells_ads_from_the_same_site() {
        assert_eq!(site("https://www.cine.com.mx/a?b"), site("https://cdn.cine.com.mx:8443"));
        assert_ne!(site("https://uno.com.mx"), site("https://dos.com.mx"));
        assert_ne!(site("https://cine.tv"), site("https://cine.tv.anuncio.com"));
        assert_eq!(host("https://cine.tv@anuncio.com/x"), "anuncio.com");
        assert!(is_login("https://accounts.google.com/o/oauth2"));
        assert!(!is_login("https://accounts.google.com.anuncio.com/"));
    }

    #[test]
    fn pointer_stays_on_screen() {
        let mut page = Page { size: (100.0, 50.0), at: (50.0, 25.0), zoom: 1.0, density: 1.0 };
        page.calls(Input::Move(500.0, f64::NAN));
        assert_eq!(page.at, (99.0, 25.0));
        page.calls(Input::Move(-500.0, -500.0));
        assert_eq!(page.at, (0.0, 0.0));
    }
}
