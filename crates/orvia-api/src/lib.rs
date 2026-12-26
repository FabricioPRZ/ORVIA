mod pairing;
mod socket;
pub use socket::{Command, Handler};

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    response::Html,
    routing::{get, post},
};
use pairing::Pairing;
use qrcode::{QrCode, render::svg};
use serde::{Deserialize, Serialize};
use std::{
    io,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::{net::TcpListener, sync::watch};

type Shared = Arc<Mutex<Pairing>>;

#[derive(Deserialize)]
struct PairRequest {
    code: String,
    name: String,
}

#[derive(Serialize)]
struct PairResponse {
    token: String,
}

#[derive(Serialize)]
struct Approval {
    approved: bool,
}

#[derive(Serialize)]
pub struct Status {
    url: String,
    code: Option<String>,
    qr: Option<String>,
    pending: Option<String>,
}

fn lock(shared: &Shared) -> MutexGuard<'_, Pairing> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

async fn pair(
    State(shared): State<Shared>,
    Json(req): Json<PairRequest>,
) -> Result<Json<PairResponse>, StatusCode> {
    lock(&shared)
        .request(&req.code, &req.name)
        .map(|token| Json(PairResponse { token }))
        .ok_or(StatusCode::FORBIDDEN)
}

async fn approval(
    State(shared): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Approval>, StatusCode> {
    headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|token| lock(&shared).is_approved(token))
        .map(|approved| Json(Approval { approved }))
        .ok_or(StatusCode::UNAUTHORIZED)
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
    pairing: Shared,
    _stop: watch::Sender<()>,
}

impl Server {
    pub async fn start(addr: SocketAddr, handler: Handler) -> io::Result<Self> {
        let listener = TcpListener::bind(addr).await?;
        let addr = listener.local_addr()?;
        let (stop, alive) = watch::channel(());
        let pairing = Shared::default();
        lock(&pairing).new_code()?;

        let app = Router::new()
            .route("/", get(|| async { Html(include_str!("page.html")) }))
            .route("/pair", post(pair))
            .route("/status", get(approval))
            .with_state(pairing.clone())
            .merge(socket::router(pairing.clone(), handler, alive.clone()));

        let mut stopped = alive;
        tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async move {
                let _ = stopped.changed().await;
            });
            if let Err(e) = server.await {
                eprintln!("servidor remoto: {e}");
            }
        });
        Ok(Self {
            addr,
            pairing,
            _stop: stop,
        })
    }

    pub fn status(&self) -> Status {
        let pairing = lock(&self.pairing);
        let url = format!("http://{}", self.addr);
        let code = pairing.code().map(str::to_string);
        let qr = code
            .as_ref()
            .and_then(|c| QrCode::new(format!("{url}/#{c}")).ok())
            .map(|q| q.render::<svg::Color>().min_dimensions(220, 220).build());
        let pending = pairing.pending_name().map(str::to_string);
        Status {
            url,
            code,
            qr,
            pending,
        }
    }

    pub fn decide(&self, accept: bool) {
        lock(&self.pairing).decide(accept);
    }

    pub fn new_code(&self) -> io::Result<()> {
        lock(&self.pairing).new_code()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    #[tokio::test]
    async fn serves_the_page() {
        let server = Server::start("127.0.0.1:0".parse().unwrap(), Arc::new(|_| {}))
            .await
            .unwrap();
    }
}
