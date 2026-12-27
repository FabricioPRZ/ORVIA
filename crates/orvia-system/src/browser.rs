//! Accesos web en un navegador instalado, a pantalla completa y con perfil propio.
//! El WebView de Tauri en Linux no reproduce DRM (Netflix y similares); Chrome y Edge sí.
//! Los navegadores basados en Chromium se manejan con el teléfono por su protocolo DevTools.
use crate::process::{Running, command};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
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
    orders: Option<mpsc::UnboundedSender<Order>>,
    playing: Arc<Mutex<Option<Playing>>>,
}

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
fn enable_widevine(profile: &Path) -> io::Result<()> {
    let file = profile.join("Local State");
    let mut state: Value =
        fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
    if state["brave"]["widevine_opted_in"] != true {
        if !state["brave"].is_object() {
            state["brave"] = json!({});
        }
        state["brave"]["widevine_opted_in"] = true.into();
        fs::write(file, state.to_string())?;
    }
    Ok(())
}

impl Session {
    /// Debe llamarse dentro de un runtime de Tokio. La música usa un perfil aparte para
    /// poder seguir sonando mientras se abre otra página.
    pub fn open(browser: &Browser, data_dir: &Path, url: &str, music: bool) -> io::Result<Self> {
        // Perfil propio: conserva las sesiones iniciadas y no toca el navegador personal
        let folder = format!(
            "{}{}",
            browser.name.to_lowercase().replace(' ', "-"),
            if music { "-music" } else { "" }
        );
        let base = browser.profile.clone().unwrap_or_else(|| data_dir.join("browsers"));
        let profile = base.join(folder);
        fs::create_dir_all(&profile)?;
        #[cfg(target_os = "linux")]
        close_leftover(&profile);
        if browser.name == "Brave" {
            enable_widevine(&profile)?;
        }
        let mut cmd = command(&browser.launch[0]);
        cmd.args(&browser.launch[1..]);
        let port_file = profile.join("DevToolsActivePort");
        if browser.chromium {
            let _ = fs::remove_file(&port_file);
            cmd.arg(format!("--user-data-dir={}", profile.display())).args([
                "--remote-debugging-port=0", // solo escucha en este equipo
                "--no-first-run",
                "--no-default-browser-check",
                "--hide-crash-restore-bubble",
                "--kiosk",
            ]);
            if music {
                cmd.args(["--disable-background-timer-throttling", "--disable-renderer-backgrounding"]);
                // Wayland no deja que una app recupere su ventana minimizada; X11 sí
                #[cfg(target_os = "linux")]
                cmd.arg("--ozone-platform=x11");
            }
            cmd.arg(url);
        } else {
            cmd.args(["--new-instance", "--profile"]).arg(&profile).args(["--kiosk", url]);
        }
        let flatpak = (browser.launch[0] == "flatpak").then(|| browser.launch[2].clone());
        let running = Running::spawn(cmd, flatpak)?;
        let playing = Arc::new(Mutex::new(None));
        let shared = playing.clone();
        let orders = browser.chromium.then(|| {
            let (tx, rx) = mpsc::unbounded_channel();
            tokio::spawn(async move {
                if let Err(e) = drive(port_file, rx, music.then_some(shared)).await {
                    tracing::warn!("control del navegador: {e}");
                }
            });
            tx
        });
        Ok(Self { running, orders, playing })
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

    pub fn media(&self, action: Media) {
        self.order(Order::Media(action));
    }

    pub fn hide(&self, hidden: bool) {
        self.order(Order::Hide(hidden));
    }

    pub fn playing(&self) -> Option<Playing> {
        self.playing.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn is_alive(&mut self) -> bool {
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

/// Si ORVIA se cerró de golpe, su navegador puede seguir abierto con este perfil: uno nuevo le
/// pasaría la página y terminaría, y el teléfono se quedaría sin nada que controlar.
#[cfg(target_os = "linux")]
fn close_leftover(profile: &Path) {
    // El navegador deja aquí un enlace «equipo-pid»
    let Some(pid) = fs::read_link(profile.join("SingletonLock"))
        .ok()
        .and_then(|lock| lock.to_str()?.rsplit('-').next()?.parse::<libc::pid_t>().ok())
        .filter(|pid| *pid > 1)
    else {
        return;
    };
    // El número puede ser ya de otro programa
    let ours = || {
        fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| {
            String::from_utf8_lossy(&line).split('\0').any(|arg| arg == format!("--user-data-dir={}", profile.display()))
        })
    };
    for signal in [libc::SIGTERM, libc::SIGKILL] {
        if !ours() {
            return;
        }
        // SAFETY: solo envía una señal al navegador que ORVIA abrió con este perfil
        unsafe { libc::kill(pid, signal) };
        for _ in 0..30 {
            if !ours() {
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

struct Page {
    size: (f64, f64),
    at: (f64, f64),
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

    fn cursor(&self) -> (&'static str, Value) {
        let quad: Vec<f64> =
            ARROW.iter().flat_map(|(x, y)| [self.at.0 + x, self.at.1 + y]).collect();
        ("Overlay.highlightQuad", json!({
            "quad": quad,
            "color": { "r": 255, "g": 255, "b": 255, "a": 0.95 },
            "outlineColor": { "r": 0, "g": 0, "b": 0, "a": 0.85 },
        }))
    }
}

/// Una pestaña o ventana del navegador.
struct Tab {
    session: String,
    /// Falso para anuncios que se abren detrás y páginas precargadas.
    visible: bool,
}

/// La que se ve; si hay varias, la última en abrirse.
fn current(tabs: &[Tab]) -> Option<&str> {
    tabs.iter().rfind(|t| t.visible).or(tabs.last()).map(|t| t.session.as_str())
}

/// Guarda los botones de la página (siguiente, pausa…) para poder pulsarlos desde fuera.
const MEDIA: &str = r#"(() => {
  if (window.__orvia || !navigator.mediaSession) return;
  const ms = navigator.mediaSession, handlers = {}, set = ms.setActionHandler.bind(ms);
  ms.setActionHandler = (name, f) => { handlers[name] = f; return set(name, f); };
  const element = () => [...document.querySelectorAll("audio,video")].find((e) => e.currentSrc);
  const playing = () => ms.playbackState === "none" ? !!element() && !element().paused : ms.playbackState === "playing";
  Object.defineProperty(window, "__orvia", { value: {
    now() {
      const m = ms.metadata;
      if (!m) return null;
      const art = [...m.artwork].pop()?.src || "";
      return { title: m.title, artist: m.artist, artwork: art, playing: playing() };
    },
    act(name) {
      if (name === "toggle") name = playing() ? "pause" : "play";
      if (name === "pause" && !playing()) return;
      if (handlers[name]) handlers[name]({ action: name });
      else if (name === "play" || name === "pause") element()?.[name]();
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
}

/// `music`: dónde dejar lo que suena; solo se vigila en las apps de música.
async fn drive(
    port_file: PathBuf,
    mut rx: mpsc::UnboundedReceiver<Order>,
    music: Option<Arc<Mutex<Option<Playing>>>>,
) -> Result<(), Error> {
    let url = endpoint(&port_file).await?;
    let (socket, _) = timeout(Duration::from_secs(10), connect_async(url)).await??;
    let (out, mut incoming) = socket.split();
    let mut link = Link { out, id: 0 };
    let attach = json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true });
    link.call(None, "Target.setAutoAttach", attach).await?;

    let mut tabs: Vec<Tab> = Vec::new();
    // Preguntas de visibilidad sin responder: id de la llamada y pestaña
    let mut asked: Vec<(u64, String)> = Vec::new();
    // Aviso de la página (confirmar, escribir…) que bloquea todo hasta responderlo
    let mut dialog: Option<String> = None;
    let mut moved: Option<Instant> = None;
    let mut page = Page { size: (1280.0, 720.0), at: (640.0, 360.0) };
    let mut window = None;
    let (mut ask_window, mut ask_media, mut ask_size) = (0, 0, 0);
    let mut clock = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            // Lo enviado antes de que haya página espera en la cola
            order = rx.recv(), if !tabs.is_empty() => {
                let Some(order) = order else { return Ok(()) };
                let Some(tab) = current(&tabs) else { continue };
                match order {
                    Order::Quit => { link.call(None, "Browser.close", json!({})).await?; }
                    Order::Input(input) => {
                        if let Some(owner) = &dialog {
                            let accept = match input {
                                Input::Select | Input::Click => true,
                                Input::Back => false,
                                _ => continue,
                            };
                            let params = json!({ "accept": accept });
                            link.call(Some(owner), "Page.handleJavaScriptDialog", params).await?;
                            continue;
                        }
                        if matches!(input, Input::Move(..)) {
                            moved = Some(Instant::now());
                        }
                        // En una ventana recién abierta no hay a dónde volver: se cierra
                        if matches!(input, Input::Back) && tabs.len() > 1 {
                            let params = json!({ "expression": "document.fullscreenElement ? \
                                document.exitFullscreen() : history.length > 1 ? history.back() : close()" });
                            link.call(Some(tab), "Runtime.evaluate", params).await?;
                            continue;
                        }
                        for (method, params) in page.calls(input) {
                            link.call(Some(tab), method, params).await?;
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
                        link.call(Some(tab), "Runtime.evaluate", params).await?;
                    }
                    Order::Hide(hidden) => if let Some(id) = &window {
                        // DevTools exige pasar por «normal» entre los demás estados
                        for state in ["normal", if hidden { "minimized" } else { "fullscreen" }] {
                            let params = json!({ "windowId": id, "bounds": { "windowState": state } });
                            link.call(Some(tab), "Browser.setWindowBounds", params).await?;
                        }
                        if !hidden {
                            link.call(Some(tab), "Page.bringToFront", json!({})).await?;
                        }
                    }
                }
            }
            _ = clock.tick(), if !tabs.is_empty() => {
                asked.retain(|(_, s)| tabs.iter().any(|t| t.session == *s));
                for tab in &tabs {
                    // Una pestaña atascada no acumula preguntas
                    if !asked.iter().any(|(_, s)| *s == tab.session) {
                        let params = json!({ "expression": "document.visibilityState", "returnByValue": true });
                        let id = link.call(Some(&tab.session), "Runtime.evaluate", params).await?;
                        asked.push((id, tab.session.clone()));
                    }
                }
                let tab = current(&tabs);
                ask_size = link.call(tab, "Page.getLayoutMetrics", json!({})).await?;
                if music.is_some() {
                    let params = json!({ "expression": "window.__orvia?.now()", "returnByValue": true });
                    ask_media = link.call(tab, "Runtime.evaluate", params).await?;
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
                    Some(Ok(Message::Close(_))) | None => return Ok(()),
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return Err(e.into()),
                };
                let event: Value = serde_json::from_str(&text)?;
                let session = event["params"]["sessionId"].as_str();
                match (event["method"].as_str(), session) {
                    (Some("Target.attachedToTarget"), Some(s))
                        if event["params"]["targetInfo"]["type"] == "page" =>
                    {
                        tabs.push(Tab { session: s.into(), visible: false });
                        // Las ventanas que abre la página se quedan en blanco hasta darles paso
                        link.call(Some(s), "Runtime.runIfWaitingForDebugger", json!({})).await?;
                        for domain in ["Page.enable", "DOM.enable", "Overlay.enable"] {
                            link.call(Some(s), domain, json!({})).await?;
                        }
                        if music.is_some() {
                            let script = json!({ "source": MEDIA });
                            link.call(Some(s), "Page.addScriptToEvaluateOnNewDocument", script).await?;
                            // La página ya empezó sin el script: se recarga una vez
                            let reload = json!({ "expression": "window.__orvia || location.reload()" });
                            link.call(Some(s), "Runtime.evaluate", reload).await?;
                            ask_window = link.call(Some(s), "Browser.getWindowForTarget", json!({})).await?;
                        }
                    }
                    (Some("Target.detachedFromTarget"), Some(s)) => {
                        tabs.retain(|t| t.session != s);
                        dialog = dialog.filter(|d| d != s);
                    }
                    (Some("Page.javascriptDialogOpening"), _) => if let Some(s) = event["sessionId"].as_str() {
                        if ["alert", "beforeunload"].iter().any(|t| event["params"]["type"] == *t) {
                            let params = json!({ "accept": true });
                            link.call(Some(s), "Page.handleJavaScriptDialog", params).await?;
                        } else {
                            dialog = Some(s.into());
                        }
                    },
                    (Some("Page.javascriptDialogClosed"), _) => dialog = None,
                    _ => {}
                }
                let id = event["id"].as_u64();
                if id == Some(ask_window) {
                    window = event["result"].get("windowId").cloned();
                    continue;
                }
                let value = &event["result"]["result"]["value"];
                if id == Some(ask_media) {
                    if let Some(music) = &music {
                        *music.lock().unwrap_or_else(|e| e.into_inner()) =
                            serde_json::from_value(value.clone()).ok();
                    }
                    continue;
                }
                if id == Some(ask_size) {
                    let view = &event["result"]["cssVisualViewport"];
                    if let (Some(w), Some(h)) = (view["clientWidth"].as_f64(), view["clientHeight"].as_f64()) {
                        if w >= 1.0 && h >= 1.0 {
                            page.size = (w, h);
                        }
                    }
                } else if let Some(i) = asked.iter().position(|(ask, _)| id == Some(*ask)) {
                    let (_, session) = asked.swap_remove(i);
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
        let mut session = Session::open(&found("Chromium", launch, None), &dir, &url, true).unwrap();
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

    #[cfg(target_os = "linux")]
    #[test]
    fn closes_only_its_own_leftover() {
        let dir = std::env::temp_dir().join(format!("orvia-leftover-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (profile, closed) in [(dir.join("otro"), false), (dir.clone(), true)] {
            let mut browser = std::process::Command::new("sh")
                .args(["-c", "read x", "sh", &format!("--user-data-dir={}", profile.display())])
                .stdin(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            // Espera a que el proceso ya sea `sh`
            std::thread::sleep(Duration::from_millis(200));
            let lock = dir.join("SingletonLock");
            let _ = fs::remove_file(&lock);
            std::os::unix::fs::symlink(format!("mi-equipo-{}", browser.id()), &lock).unwrap();
            close_leftover(&dir);
            assert_eq!(browser.try_wait().unwrap().is_some(), closed);
            let _ = browser.kill();
            let _ = browser.wait();
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn widevine_keeps_other_settings() {
        let dir = std::env::temp_dir().join(format!("orvia-widevine-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Local State"), r#"{"brave":{"x":1},"y":2}"#).unwrap();
        enable_widevine(&dir).unwrap();
        let state: Value = serde_json::from_slice(&fs::read(dir.join("Local State")).unwrap()).unwrap();
        assert_eq!(state, json!({ "brave": { "x": 1, "widevine_opted_in": true }, "y": 2 }));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn follows_the_visible_tab() {
        let tab = |session: &str, visible| Tab { session: session.into(), visible };
        assert_eq!(current(&[]), None);
        assert_eq!(current(&[tab("a", false)]), Some("a"));
        // Un anuncio abierto detrás no se queda con el puntero
        assert_eq!(current(&[tab("a", true), tab("anuncio", false)]), Some("a"));
        assert_eq!(current(&[tab("a", false), tab("nueva", true)]), Some("nueva"));
    }

    #[test]
    fn pointer_stays_on_screen() {
        let mut page = Page { size: (100.0, 50.0), at: (50.0, 25.0) };
        page.calls(Input::Move(500.0, f64::NAN));
        assert_eq!(page.at, (99.0, 25.0));
        page.calls(Input::Move(-500.0, -500.0));
        assert_eq!(page.at, (0.0, 0.0));
    }
}
