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
    time::Duration,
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
    #[serde(skip)]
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
    input: Option<mpsc::UnboundedSender<Input>>,
}

/// El primer navegador compatible que haya instalado, con los que admiten DRM delante.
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
        ("Google Chrome", "google-chrome-stable"),
        ("Google Chrome", "google-chrome"),
        ("Microsoft Edge", "microsoft-edge-stable"),
        ("Microsoft Edge", "microsoft-edge"),
        ("Brave", "brave-browser"),
    ];
    const FLATPAK: &[(&str, &str)] = &[
        ("Google Chrome", "com.google.Chrome"),
        ("Microsoft Edge", "com.microsoft.Edge"),
        ("Brave", "com.brave.Browser"),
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
    all
}

#[cfg(windows)]
fn candidates() -> Vec<Browser> {
    const PATHS: &[(&str, &str)] = &[
        ("Google Chrome", r"Google\Chrome\Application\chrome.exe"),
        ("Microsoft Edge", r"Microsoft\Edge\Application\msedge.exe"),
        ("Brave", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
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
    ["Google Chrome", "Microsoft Edge", "Brave", "Chromium", "Firefox"]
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

impl Session {
    /// Debe llamarse dentro de un runtime de Tokio.
    pub fn open(browser: &Browser, data_dir: &Path, url: &str) -> io::Result<Self> {
        // Perfil aparte: conserva las sesiones iniciadas y no toca el navegador personal
        let profile = browser.profile.clone().unwrap_or_else(|| {
            data_dir.join(if browser.chromium { "browser" } else { "browser-firefox" })
        });
        fs::create_dir_all(&profile)?;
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
                url,
            ]);
        } else {
            cmd.args(["--new-instance", "--profile"]).arg(&profile).args(["--kiosk", url]);
        }
        // Se cierra como `flatpak run <id>`: su identificador es el último argumento
        let flatpak = (browser.launch[0] == "flatpak").then(|| browser.launch[2].clone());
        let running = Running::spawn(cmd, flatpak)?;
        let input = browser.chromium.then(|| {
            let (tx, rx) = mpsc::unbounded_channel();
            tokio::spawn(async move {
                if let Err(e) = drive(port_file, rx).await {
                    tracing::warn!("control del navegador: {e}");
                }
            });
            tx
        });
        Ok(Self { running, input })
    }

    /// Falso si el navegador no se puede manejar desde el teléfono (Firefox).
    pub fn controllable(&self) -> bool {
        self.input.as_ref().is_some_and(|tx| !tx.is_closed())
    }

    pub fn send(&self, input: Input) {
        if let Some(tx) = &self.input {
            let _ = tx.send(input);
        }
    }

    pub fn is_alive(&mut self) -> bool {
        self.running.is_alive()
    }

    /// Pide el cierre ordenado, para no perder sesiones, y si no responde lo fuerza.
    pub fn close(&mut self) {
        self.send(Input::Quit);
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

/// Puntero dibujado sobre la página: los eventos sintéticos no mueven el del sistema.
const CURSOR: &str = r#"((x, y) => {
  let c = document.getElementById("orvia-cursor");
  const parent = document.fullscreenElement || document.documentElement;
  if (!c) {
    c = document.createElement("div");
    c.id = "orvia-cursor";
    c.style.cssText = "all:initial;position:fixed;width:26px;height:26px;margin:-13px;border-radius:50%;background:#ffffffd9;border:2px solid #0009;box-sizing:border-box;pointer-events:none;z-index:2147483647;transition:opacity .3s";
  }
  if (c.parentNode !== parent) parent.append(c);
  c.style.left = x + "px"; c.style.top = y + "px"; c.style.opacity = 1;
  clearTimeout(window.__orviaCursor);
  window.__orviaCursor = setTimeout(() => { c.style.opacity = 0; }, 3000);
  return [innerWidth, innerHeight];
})"#;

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
            Input::Scroll(_) | Input::Home | Input::Quit => vec![],
        }
    }

    fn cursor(&self) -> (&'static str, Value) {
        let expression = format!("{CURSOR}({}, {})", self.at.0, self.at.1);
        ("Runtime.evaluate", json!({ "expression": expression, "returnByValue": true }))
    }
}

async fn drive(port_file: PathBuf, mut rx: mpsc::UnboundedReceiver<Input>) -> Result<(), Error> {
    let url = endpoint(&port_file).await?;
    let (socket, _) = timeout(Duration::from_secs(10), connect_async(url)).await??;
    let (mut out, mut incoming) = socket.split();
    let mut id = 1u64;
    let attach = json!({ "id": id, "method": "Target.setAutoAttach", "params":
        { "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true } });
    out.send(Message::text(attach.to_string())).await?;

    // Pestañas en orden de apertura; se controla la última, que es la visible
    let mut tabs: Vec<String> = Vec::new();
    let mut page = Page { size: (1280.0, 720.0), at: (640.0, 360.0) };
    loop {
        tokio::select! {
            // Lo enviado antes de que haya página espera en la cola
            input = rx.recv(), if !tabs.is_empty() => {
                let Some(input) = input else { return Ok(()) };
                id += 1;
                if input == Input::Quit {
                    let close = json!({ "id": id, "method": "Browser.close" });
                    out.send(Message::text(close.to_string())).await?;
                    continue;
                }
                let Some(tab) = tabs.last() else { continue };
                for (method, params) in page.calls(input) {
                    id += 1;
                    let call = json!({ "id": id, "sessionId": tab, "method": method, "params": params });
                    out.send(Message::text(call.to_string())).await?;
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
                        if event["params"]["targetInfo"]["type"] == "page" => tabs.push(s.into()),
                    (Some("Target.detachedFromTarget"), Some(s)) => tabs.retain(|t| t != s),
                    _ => {}
                }
                // Respuesta del puntero: tamaño real de la página
                if let Some([w, h]) = event["result"]["result"]["value"].as_array().map(Vec::as_slice)
                    && let (Some(w), Some(h)) = (w.as_f64(), h.as_f64())
                        && w >= 1.0 && h >= 1.0 {
                            page.size = (w, h);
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
                    const say=t=>fetch('/'+t);
                    onkeydown=e=>{ if(e.key!=='Unidentified') say('key-'+e.key) };
                    onclick=e=>say('click-'+e.clientX+'-'+e.clientY);
                    i.oninput=()=>say('text-'+i.value); say('ready')</script>";
                let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\
                    Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
            }
        });
        let dir = std::env::temp_dir().join(format!("orvia-browser-{}", std::process::id()));
        let args = ["--headless=new", "--no-sandbox", "--window-size=1280,720"];
        let launch = std::iter::once(bin).chain(args.map(String::from)).collect();
        let mut session = Session::open(&found("Chromium", launch, None), &dir, &url).unwrap();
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
        tokio::task::spawn_blocking(move || {
            session.close();
            assert!(!session.is_alive());
        }).await.unwrap();
        fs::remove_dir_all(dir).unwrap();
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
