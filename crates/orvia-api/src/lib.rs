//! API local de ORVIA Remote. Sin vinculación, por decisión del propietario:
//! cualquiera en la red local puede controlar la TV.
mod socket;
mod wallpaper;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderMap, header},
    response::Html,
    routing::{get, post},
};
use qrcode::{QrCode, render::svg};
pub use socket::{Command, Handler};
use std::{
    io,
    net::{IpAddr, SocketAddr, UdpSocket},
    path::PathBuf,
};
use tokio::{net::TcpListener, sync::watch};

#[derive(Clone)]
struct Context {
    host: String,
    wallpaper: PathBuf,
    handler: Handler,
    alive: watch::Receiver<()>,
}

/// Evita que una web abierta en otro equipo controle la TV desde su navegador.
fn same_origin(headers: &HeaderMap, host: &str) -> bool {
    let value = |name| headers.get(name).and_then(|v| v.to_str().ok());
    value(header::HOST) == Some(host)
        && value(header::ORIGIN) == Some(format!("http://{host}").as_str())
}

pub fn lan_ip() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect("192.0.2.1:9")?; // UDP: elige interfaz sin enviar datos
    match socket.local_addr()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Ok(ip.into()),
        _ => Err(io::Error::other("no hay una red local privada")),
    }
}

/// El servidor se detiene al soltar este valor.
pub struct Server {
    addr: SocketAddr,
    _stop: watch::Sender<()>,
}

impl Server {
    pub async fn start(addr: SocketAddr, wallpaper: PathBuf, handler: Handler) -> io::Result<Self> {
        let listener = TcpListener::bind(addr).await?;
        let addr = listener.local_addr()?;
        let (stop, alive) = watch::channel(());
        let mut stopped = alive.clone();
        let app = Router::new()
            .route("/", get(|| async { Html(include_str!("page.html")) }))
            .route("/ws", get(socket::upgrade))
            .route("/wallpaper", post(wallpaper::upload))
            .layer(DefaultBodyLimit::max(wallpaper::MAX_BYTES))
            .with_state(Context { host: addr.to_string(), wallpaper, handler, alive });
        tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async move {
                let _ = stopped.changed().await;
            });
            if let Err(e) = server.await {
                eprintln!("servidor remoto: {e}");
            }
        });
        Ok(Self { addr, _stop: stop })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn qr_svg(&self) -> Option<String> {
        let code = QrCode::new(self.url()).ok()?;
        Some(code.render::<svg::Color>().min_dimensions(160, 160).build())
    }
}
