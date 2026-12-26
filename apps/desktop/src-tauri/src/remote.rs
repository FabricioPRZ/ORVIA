use orvia_api::{Server, lan_ip};
use serde::Serialize;
use std::{fs, net::SocketAddr, path::PathBuf, sync::Arc};
use tauri::{AppHandle, Emitter, Manager, State, async_runtime::Mutex, ipc::Response};

const PORT: u16 = 8787;

#[derive(Default)]
pub struct Remote(Mutex<Option<Server>>);

#[derive(Serialize)]
pub struct Info {
    url: String,
    qr: Option<String>,
}

fn wallpaper_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("wallpaper.jpg"))
}

/// Arranca el control remoto y lo reinicia si cambia la IP (cambio de red).
#[tauri::command]
pub async fn remote_info(app: AppHandle, remote: State<'_, Remote>) -> Result<Info, String> {
    let mut current = remote.0.lock().await;
    let addr = SocketAddr::new(lan_ip().map_err(|e| e.to_string())?, PORT);
    if current.as_ref().is_none_or(|s| s.addr() != addr) {
        *current = None;
        let path = wallpaper_path(&app)?;
        let server = Server::start(
            addr,
            path,
            Arc::new(move |command| {
                let _ = app.emit("remote-command", command);
            }),
        )
        .await
        .map_err(|e| e.to_string())?;
        *current = Some(server);
    }
    let server = current.as_ref().ok_or("control remoto apagado")?;
    Ok(Info { url: server.url(), qr: server.qr_svg() })
}

/// Bytes vacíos si todavía no hay foto.
#[tauri::command]
pub fn wallpaper(app: AppHandle) -> Result<Response, String> {
    Ok(Response::new(fs::read(wallpaper_path(&app)?).unwrap_or_default()))
}
