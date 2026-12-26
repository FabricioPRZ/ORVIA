use crate::tv::SharedTv;
use orvia_api::{Server, lan_ip, qr_svg};
use serde::Serialize;
use std::{net::SocketAddr, sync::Arc};
use tauri::{State, async_runtime::Mutex};

const PORT: u16 = 8787;

#[derive(Default)]
pub struct Remote(Mutex<Option<Server>>);

#[derive(Serialize)]
pub struct Info {
    url: String,
    qr: Option<String>,
    /// La red propia de ORVIA, si está emitiendo.
    network: Option<OwnNetwork>,
}

#[derive(Serialize)]
struct OwnNetwork {
    ssid: String,
    password: String,
    qr: Option<String>,
}

impl Remote {
    pub fn in_use(&self) -> bool {
        self.0.blocking_lock().as_ref().is_some_and(|s| s.phones() > 0)
    }
}

/// Arranca el control remoto y lo reinicia si cambia la IP (cambio de red).
#[tauri::command]
pub async fn remote_info(
    tv: State<'_, SharedTv>,
    remote: State<'_, Remote>,
) -> Result<Info, String> {
    let hotspot = tv.network.hotspot();
    let mut current = remote.0.lock().await;
    let ip = match &hotspot {
        Some(h) => h.ip.into(),
        None => lan_ip().map_err(|e| e.to_string())?,
    };
    let addr = SocketAddr::new(ip, PORT);
    if current.as_ref().is_none_or(|s| s.addr() != addr) {
        *current = None;
        let server = Server::start(addr, Arc::new(tv.inner().clone())).await;
        *current = Some(server.map_err(|e| e.to_string())?);
    }
    let server = current.as_ref().ok_or("control remoto apagado")?;
    Ok(Info {
        qr: qr_svg(&server.url()),
        url: server.url(),
        network: hotspot.map(|h| OwnNetwork {
            qr: qr_svg(&format!("WIFI:T:WPA;S:{};P:{};;", h.ssid, h.password)),
            ssid: h.ssid,
            password: h.password,
        }),
    })
}
