//! API local de ORVIA Remote. Sin vinculación, por decisión del propietario:
//! cualquiera en la red local puede controlar la TV.
pub mod images;
mod routes;
mod socket;

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
pub use axum::body::Bytes;
use orvia_core::Home;
pub use orvia_system::browser::{Input, Media};
use orvia_system::{feeds::Club, network::Wifi, programs::Program};
use serde::Deserialize;
use qrcode::{QrCode, render::svg};
use std::{
    io,
    net::{IpAddr, SocketAddr, UdpSocket},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::{net::TcpListener, sync::watch};

/// Qué cambió, para que la TV vuelva a leer solo eso.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Wallpaper,
    Photos,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileAction {
    Add(String),
    Rename { id: u64, name: String },
    Remove(u64),
    Use(u64),
}

/// Lo que el teléfono puede pedir. Las funciones pueden bloquear.
pub trait Tv: Send + Sync + 'static {
    fn input(&self, input: Input);
    fn state(&self) -> serde_json::Value;
    /// `profile` es para el que se hizo el cambio: si ya se usa otro, no se guarda.
    fn save_home(&self, home: Home, profile: Option<u64>) -> Result<(), String>;
    fn edit_profiles(&self, action: ProfileAction) -> Result<(), String>;
    /// Pone una escena, o la quita con `None`.
    fn set_scene(&self, id: Option<u64>) -> Result<(), String>;
    /// `name`, si llega, es como se recordará en «Seguir viendo».
    fn launch(&self, id: &str, name: Option<String>) -> Result<(), String>;
    fn clear_recents(&self) -> Result<(), String>;
    /// Enseña la cuenta regresiva y los fuegos artificiales sin esperar a su hora.
    fn try_countdown(&self);
    fn show_photo(&self, photo: Bytes);
    fn shown(&self) -> Vec<Bytes>;
    fn end_show(&self);
    fn clubs(&self, league: &str) -> Result<Vec<Club>, String>;
    fn wallpaper(&self) -> images::Wallpaper;
    fn media(&self, action: Media);
    /// Cambia al modo para iniciar sesión en la app abierta, o vuelve de él.
    fn sign_in(&self, on: bool) -> Result<(), String>;
    fn show_ambient(&self);
    /// Cierra la app de música que sigue sonando de fondo.
    fn close_music(&self);
    fn programs(&self) -> Vec<Program>;
    fn install(&self, id: &str) -> Result<(), String>;
    fn networks(&self) -> Result<Vec<Wifi>, String>;
    fn connect(&self, ssid: String, password: String) -> Result<(), String>;
    fn changed(&self, change: Change);
    /// Avisa de cada cambio de estado, para refrescar los teléfonos abiertos.
    fn changes(&self) -> watch::Receiver<()>;
    fn images_dir(&self) -> PathBuf;
}

#[derive(Clone)]
struct Context {
    host: Arc<str>,
    tv: Arc<dyn Tv>,
    alive: watch::Receiver<()>,
    phones: Arc<AtomicUsize>,
}

/// Evita que una web abierta en otro equipo controle la TV desde su navegador.
/// Las lecturas normales no llevan `Origin`; `Host` basta contra el DNS rebinding.
fn allowed(method: &Method, headers: &HeaderMap, host: &str) -> bool {
    let value = |name| headers.get(name).and_then(|v| v.to_str().ok());
    let reads = method == Method::GET && !headers.contains_key(header::UPGRADE);
    let origin = match value(header::ORIGIN) {
        Some(origin) => origin.strip_prefix("http://") == Some(host),
        None => reads,
    };
    value(header::HOST) == Some(host) && origin
}

async fn guard(State(ctx): State<Context>, request: Request, next: Next) -> Response {
    if !allowed(request.method(), request.headers(), &ctx.host) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

pub fn lan_ip() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect("192.0.2.1:9")?; // UDP: elige interfaz sin enviar datos
    match socket.local_addr()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Ok(ip.into()),
        _ => Err(io::Error::other("no hay una red local privada")),
    }
}

pub fn qr_svg(text: &str) -> Option<String> {
    let code = QrCode::new(text).ok()?;
    Some(code.render::<svg::Color>().min_dimensions(160, 160).build())
}

/// El servidor se detiene al soltar este valor.
pub struct Server {
    addr: SocketAddr,
    phones: Arc<AtomicUsize>,
    _stop: watch::Sender<()>,
}

impl Server {
    pub async fn start(addr: SocketAddr, tv: Arc<dyn Tv>) -> io::Result<Self> {
        let listener = TcpListener::bind(addr).await?;
        let addr = listener.local_addr()?;
        let (stop, alive) = watch::channel(());
        let mut stopped = alive.clone();
        let phones = Arc::new(AtomicUsize::new(0));
        let ctx = Context { host: addr.to_string().into(), tv, alive, phones: phones.clone() };
        let app = Router::new()
            .route("/", get(routes::page))
            .route("/page.css", get(routes::style))
            .route("/page.js", get(routes::script))
            .route("/icon.png", get(routes::icon))
            .route("/manifest.json", get(routes::manifest))
            .route("/ws", get(socket::upgrade))
            .route("/api/state", get(routes::state))
            .route("/api/home", put(routes::save_home))
            .route("/api/launch", post(routes::launch))
            .route("/api/media", post(routes::media).delete(routes::close_music))
            .route("/api/sign-in", post(routes::sign_in))
            .route("/api/ambient", post(routes::ambient))
            .route("/api/profiles", post(routes::profiles))
            .route("/api/scene", post(routes::scene))
            .route("/api/recents", delete(routes::clear_recents))
            .route("/api/countdown", post(routes::try_countdown))
            .route("/api/leagues", get(routes::leagues))
            .route("/api/teams", get(routes::teams))
            .route("/api/show", delete(routes::end_show))
            .route("/api/show/keep", post(images::keep_shown))
            .route("/api/wallpaper", post(images::choose))
            .route("/wallpapers", get(images::presets))
            .route("/wallpapers/{id}", get(images::preset))
            .route("/api/programs", get(routes::programs))
            .route("/api/install", post(routes::install))
            .route("/api/networks", get(routes::networks).post(routes::connect))
            .layer(DefaultBodyLimit::max(64 * 1024))
            .merge(
                Router::new()
                    .route("/wallpaper", get(images::wallpaper).post(images::set_wallpaper))
                    .route("/photos", get(images::list).post(images::add))
                    .route("/show", post(images::show))
                    .layer(DefaultBodyLimit::max(images::MAX_BYTES)),
            )
            .route("/photos/{id}", get(images::photo))
            .route("/photos/{id}", delete(images::remove))
            .layer(middleware::from_fn_with_state(ctx.clone(), guard))
            .with_state(ctx);
        tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async move {
                let _ = stopped.changed().await;
            });
            if let Err(e) = server.await {
                eprintln!("servidor remoto: {e}");
            }
        });
        Ok(Self { addr, phones, _stop: stop })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Teléfonos con la página abierta.
    pub fn phones(&self) -> usize {
        self.phones.load(Ordering::Relaxed)
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }
}
