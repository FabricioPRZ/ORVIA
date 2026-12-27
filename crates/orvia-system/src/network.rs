//! Wi-Fi mediante NetworkManager (`nmcli`). En Windows y macOS no está disponible:
//! allí la red se cambia desde el propio sistema.
use crate::process::command;
use serde::Serialize;
use std::{
    io,
    net::Ipv4Addr,
    process::Stdio,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

const PROFILE: &str = "orvia-hotspot";
/// Tiempo sin conexión antes de crear la red propia.
const GRACE: Duration = Duration::from_secs(25);
/// Tiempo con el Wi-Fi apagado antes de volver a encenderlo.
const RADIO: Duration = Duration::from_secs(8);
/// Cada cuánto se suelta la red propia, si nadie la usa, para volver a la de siempre.
const RETRY: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wifi {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
    /// Redes de empresa (802.1X): piden usuario y no se admiten.
    pub enterprise: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hotspot {
    pub ssid: String,
    pub password: String,
    pub ip: Ipv4Addr,
}

type Run = Box<dyn Fn(&[&str]) -> io::Result<String> + Send + Sync>;

struct State {
    hotspot: Option<Hotspot>,
    wifis: Vec<Wifi>,
    offline_since: Option<Instant>,
    /// Ya se intentó encender el Wi-Fi en este corte.
    radio_tried: bool,
    hotspot_since: Instant,
    pending: Option<(String, String)>,
    message: Option<String>,
}

pub struct Network {
    run: Run,
    state: Mutex<State>,
    pause: Duration,
}

impl Default for Network {
    fn default() -> Self {
        Self::new(Box::new(nmcli), Duration::from_secs(4))
    }
}

fn nmcli(args: &[&str]) -> io::Result<String> {
    if !cfg!(target_os = "linux") {
        return Err(io::Error::other("no disponible en este sistema"));
    }
    let out =
        command("nmcli").env("LC_ALL", "C").args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).output()?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    // Solo el error de nmcli: los argumentos pueden llevar una contraseña
    Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_owned()))
}

/// Campos de `nmcli -t`, que escapa `:` y `\` con una barra invertida.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.last_mut().expect("nunca vacío").extend(chars.next()),
            ':' => out.push(String::new()),
            c => out.last_mut().expect("nunca vacío").push(c),
        }
    }
    out
}

struct Device {
    name: String,
    wifi: bool,
    ready: bool,
    /// El sistema la gestiona, aunque el Wi-Fi esté apagado.
    managed: bool,
    online: bool,
}

impl Network {
    fn new(run: Run, pause: Duration) -> Self {
        let state = State {
            hotspot: None,
            wifis: vec![],
            offline_since: None,
            radio_tried: false,
            hotspot_since: Instant::now(),
            pending: None,
            message: None,
        };
        Self { run, state: Mutex::new(state), pause }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn devices(&self) -> io::Result<Vec<Device>> {
        let text = (self.run)(&["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"])?;
        Ok(text
            .lines()
            .map(fields)
            .filter(|f| f.len() == 4 && (f[1] == "wifi" || f[1] == "ethernet"))
            .map(|f| Device {
                wifi: f[1] == "wifi",
                ready: f[2] != "unavailable" && f[2] != "unmanaged",
                managed: f[2] != "unmanaged",
                online: f[2] == "connected" && f[3] != PROFILE,
                name: f[0].clone(),
            })
            .collect())
    }

    pub fn available(&self) -> bool {
        self.devices().is_ok_and(|d| d.iter().any(|d| d.wifi && d.managed))
    }

    pub fn hotspot(&self) -> Option<Hotspot> {
        self.state().hotspot.clone()
    }

    /// Resultado del último intento de conexión, para mostrarlo en la TV y el teléfono.
    pub fn message(&self) -> Option<String> {
        self.state().message.clone()
    }

    fn scan(&self, rescan: bool) -> io::Result<Vec<Wifi>> {
        let rescan = if rescan { "yes" } else { "auto" };
        let args = ["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", rescan];
        let mut wifis: Vec<Wifi> = Vec::new();
        for f in (self.run)(&args)?.lines().map(fields).filter(|f| f.len() == 4 && !f[3].is_empty()) {
            let wifi = Wifi {
                active: f[0] == "*",
                signal: f[1].parse().unwrap_or(0),
                secure: !f[2].is_empty() && f[2] != "--",
                enterprise: f[2].contains("802.1X"),
                ssid: f[3].clone(),
            };
            // Una red puede tener varias antenas: queda la más fuerte
            match wifis.iter_mut().find(|w| w.ssid == wifi.ssid) {
                Some(w) => {
                    w.active |= wifi.active;
                    w.signal = w.signal.max(wifi.signal);
                }
                None => wifis.push(wifi),
            }
        }
        wifis.sort_by_key(|w| (!w.active, std::cmp::Reverse(w.signal)));
        Ok(wifis)
    }

    /// Mientras ORVIA emite su red, la tarjeta no puede buscar: se usa la última lista.
    pub fn networks(&self) -> io::Result<Vec<Wifi>> {
        if self.hotspot().is_none() {
            let wifis = self.scan(false)?;
            self.state().wifis = wifis;
        }
        Ok(self.state().wifis.clone())
    }

    /// Solo deja anotado el cambio; `tick` lo hace después de que el teléfono reciba respuesta.
    pub fn request(&self, ssid: String, password: String) -> Result<(), &'static str> {
        if ssid.is_empty() || ssid.len() > 32 || ssid.starts_with('-') || ssid.contains(char::is_control) {
            return Err("nombre de red no válido");
        }
        let len = password.len();
        if len > 0 && !(8..=63).contains(&len) || password.contains(char::is_control) {
            return Err("la contraseña debe tener entre 8 y 63 caracteres");
        }
        let mut state = self.state();
        state.message = Some(format!("Conectando a {ssid}…"));
        state.pending = Some((ssid, password));
        Ok(())
    }

    /// Se llama cada pocos segundos desde un único hilo.
    /// `in_use`: hay un teléfono conectado al control remoto.
    pub fn tick(&self, own_network: bool, in_use: bool) {
        let pending = self.state().pending.take();
        if let Some((ssid, password)) = pending {
            self.change(&ssid, &password);
            return;
        }
        let Ok(devices) = self.devices() else { return };
        let active = self.hotspot().is_some();
        if devices.iter().any(|d| d.online) {
            let mut state = self.state();
            (state.offline_since, state.radio_tried) = (None, false);
            drop(state);
            if active {
                self.stop_hotspot(); // volvió el cable
            }
            return;
        }
        if !own_network {
            if active {
                self.stop_hotspot();
            }
            return;
        }
        if active {
            // Tras un corte de luz el router tarda en volver: se deja un hueco para reconectar
            if !in_use && self.state().hotspot_since.elapsed() >= RETRY {
                self.stop_hotspot();
                self.state().offline_since = Some(Instant::now());
            }
            return;
        }
        let since = *self.state().offline_since.get_or_insert_with(Instant::now);
        // Con el Wi-Fi apagado no hay red conocida ni propia: sin él se pierde el control
        let off = !devices.iter().any(|d| d.wifi && d.ready) && devices.iter().any(|d| d.wifi && d.managed);
        if off && since.elapsed() >= RADIO && !self.state().radio_tried {
            self.state().radio_tried = true;
            let result = (self.run)(&["radio", "wifi", "on"]);
            if let Err(e) = &result {
                tracing::warn!("no se pudo encender el Wi-Fi: {e}");
            }
            // Vuelve a contar: así la tarjeta puede encontrar antes la red de siempre
            let mut state = self.state();
            state.offline_since = Some(Instant::now());
            state.message = Some(match result {
                Ok(_) => "El Wi-Fi estaba apagado. Lo encendí para no perder el control.".into(),
                Err(_) => "El Wi-Fi está apagado y no pude encenderlo. Enciéndelo en el equipo.".into(),
            });
            return;
        }
        if since.elapsed() >= GRACE {
            if let Some(d) = devices.iter().find(|d| d.wifi && d.ready) {
                self.start_hotspot(&d.name);
            }
            // Si la tarjeta no puede, se reintenta tras otra espera
            let mut state = self.state();
            (state.offline_since, state.radio_tried) = (Some(Instant::now()), false);
        }
    }

    fn change(&self, ssid: &str, password: &str) {
        let had_hotspot = self.hotspot().is_some();
        if had_hotspot {
            self.stop_hotspot();
        }
        let known = (self.run)(&["-t", "-f", "NAME", "connection", "show"])
            .is_ok_and(|t| t.lines().any(|l| fields(l)[0] == ssid));
        // Al dejar de emitir, la tarjeta tarda unos segundos en volver a ver redes
        for _ in 0..4 {
            if self.scan(true).is_ok_and(|w| w.iter().any(|w| w.ssid == ssid)) {
                break;
            }
            std::thread::sleep(self.pause);
        }
        let mut args = vec!["--wait", "45", "device", "wifi", "connect", ssid];
        if !password.is_empty() {
            args.extend(["password", password]);
        }
        let result = (self.run)(&args);
        let mut message = format!("Conectado a {ssid}");
        if let Err(e) = result {
            tracing::warn!("no se pudo conectar a la red elegida: {e}");
            message = format!("No se pudo conectar a {ssid}. Revisa la contraseña.");
            if !known {
                // nmcli guarda el perfil aunque falle
                let _ = (self.run)(&["connection", "delete", "id", ssid]);
            }
            if had_hotspot
                && let Some(d) = self.devices().ok().and_then(|d| d.into_iter().find(|d| d.wifi && d.ready)) {
                    self.start_hotspot(&d.name);
                }
        }
        let mut state = self.state();
        state.message = Some(message);
        state.offline_since = None;
    }

    fn start_hotspot(&self, device: &str) {
        if let Ok(wifis) = self.scan(true) {
            self.state().wifis = wifis;
        }
        self.forget_hotspot();
        let ssid = "ORVIA";
        let password = random_password();
        // En 2,4 GHz: en 5 GHz muchas tarjetas de portátil no pueden emitir
        let started = (self.run)(&[
            "--wait", "30", "device", "wifi", "hotspot", "ifname", device, "con-name", PROFILE, "ssid", ssid,
            "band", "bg", "password", &password,
        ])
        .and_then(|_| (self.run)(&["-g", "IP4.ADDRESS", "device", "show", device]));
        let ip = started.and_then(|text| {
            let ip = text.trim().split(['/', '\n']).next().and_then(|ip| ip.parse().ok());
            ip.ok_or_else(|| io::Error::other("la red propia no tiene dirección"))
        });
        match ip {
            Ok(ip) => {
                let mut state = self.state();
                state.hotspot = Some(Hotspot { ssid: ssid.into(), password, ip });
                state.hotspot_since = Instant::now();
                state.message = None;
            }
            Err(e) => {
                tracing::warn!("no se pudo crear la red propia: {e}");
                self.forget_hotspot();
                self.state().message =
                    Some("Sin conexión. La tarjeta Wi-Fi no pudo crear una red propia.".into());
            }
        }
    }

    fn stop_hotspot(&self) {
        self.forget_hotspot();
        self.state().hotspot = None;
    }

    /// También limpia la red que quedara de un cierre inesperado.
    pub fn forget_hotspot(&self) {
        let _ = (self.run)(&["connection", "delete", "id", PROFILE]);
    }
}

/// Doce cifras: fáciles de teclear. `RandomState` toma su semilla del sistema operativo.
fn random_password() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:012}", RandomState::new().hash_one(Instant::now()) % 1_000_000_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct Fake {
        online: bool,
        off: bool,
        calls: Vec<String>,
    }

    /// Imita nmcli: solo la contraseña «correcta» conecta.
    fn network(fake: &Arc<Mutex<Fake>>) -> Network {
        let fake = fake.clone();
        let run = move |args: &[&str]| {
            let line = args.join(" ");
            let mut fake = fake.lock().unwrap();
            fake.calls.push(line.clone());
            Ok(if line.contains("DEVICE,TYPE") {
                let state = match (fake.off, fake.online) {
                    (true, _) => "unavailable:",
                    (_, true) => "connected:Casa",
                    _ => "disconnected:",
                };
                format!("wlan0:wifi:{state}\nlo:loopback:unmanaged:\n")
            } else if line.contains("IN-USE") {
                " :40:WPA2:Casa\n*:80:WPA2:Casa\n :60::Caf\\: libre\n :30:WPA2 802.1X:Oficina\n".into()
            } else if line.contains("wifi connect") {
                if !line.ends_with("correcta") {
                    return Err(io::Error::other("Secrets were required"));
                }
                fake.online = true;
                String::new()
            } else if line == "radio wifi on" {
                fake.off = false;
                String::new()
            } else if line.contains("IP4.ADDRESS") {
                "10.42.0.1/24\n".into()
            } else {
                String::new()
            })
        };
        Network::new(Box::new(run), Duration::ZERO)
    }

    fn called(fake: &Arc<Mutex<Fake>>, text: &str) -> bool {
        fake.lock().unwrap().calls.iter().any(|c| c.contains(text))
    }

    fn age(net: &Network, by: Duration) {
        let mut s = net.state();
        s.offline_since = s.offline_since.and_then(|t| t.checked_sub(by));
        s.hotspot_since = s.hotspot_since.checked_sub(by).unwrap();
    }

    #[test]
    fn merges_and_unescapes_networks() {
        let wifis = network(&Default::default()).networks().unwrap();
        assert_eq!(wifis.len(), 3);
        assert!(wifis[0].active && wifis[0].signal == 80 && wifis[0].ssid == "Casa");
        assert!(wifis[1].ssid == "Caf: libre" && !wifis[1].secure);
        assert!(wifis[2].enterprise);
    }

    #[test]
    fn creates_its_own_network_and_comes_back() {
        let fake = Default::default();
        let net = network(&fake);
        net.tick(true, false);
        assert!(net.hotspot().is_none(), "espera antes de emitir");
        age(&net, GRACE);
        net.tick(true, false);
        assert_eq!(net.hotspot().unwrap().ip, Ipv4Addr::new(10, 42, 0, 1));
        assert_eq!(net.networks().unwrap().len(), 3, "conserva la lista");

        // Con contraseña mala vuelve a emitir y olvida el perfil fallido
        net.request("Casa".into(), "equivocada".into()).unwrap();
        net.tick(true, true);
        assert!(net.hotspot().is_some());
        assert!(called(&fake, "connection delete id Casa"));
        assert!(net.message().unwrap().contains("No se pudo"));

        net.request("Casa".into(), "correcta".into()).unwrap();
        net.tick(true, true);
        assert!(net.hotspot().is_none());
        assert_eq!(net.message().unwrap(), "Conectado a Casa");
    }

    #[test]
    fn turns_the_wifi_back_on() {
        let fake: Arc<Mutex<Fake>> = Default::default();
        fake.lock().unwrap().off = true;
        let net = network(&fake);
        assert!(net.available());
        net.tick(true, false);
        assert!(!called(&fake, "radio wifi on"), "espera por si solo se está reiniciando");
        age(&net, RADIO);
        net.tick(true, false);
        assert!(called(&fake, "radio wifi on"));
        net.tick(true, false);
        assert!(net.hotspot().is_none(), "da tiempo a la red de siempre");
        age(&net, GRACE);
        net.tick(true, false);
        assert!(net.hotspot().is_some());
    }

    #[test]
    fn releases_an_unused_hotspot() {
        let net = network(&Default::default());
        net.tick(true, false);
        age(&net, GRACE);
        net.tick(true, false);
        age(&net, RETRY);
        net.tick(true, true);
        assert!(net.hotspot().is_some(), "hay un teléfono usándola");
        net.tick(true, false);
        assert!(net.hotspot().is_none());
    }

    #[test]
    fn respects_the_switch_and_bad_input() {
        let fake = Default::default();
        let net = network(&fake);
        net.tick(false, false);
        age(&net, GRACE);
        net.tick(false, false);
        assert!(!called(&fake, "hotspot ifname"));
        assert!(net.request("--ask".into(), String::new()).is_err());
        assert!(net.request("Casa".into(), "corta".into()).is_err());
        assert_eq!(random_password().len(), 12);
    }
}
