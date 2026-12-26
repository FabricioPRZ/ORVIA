use orvia_api::{lan_ip, Server, Status};
use std::{net::SocketAddr, sync::Arc};
use tauri::{async_runtime::Mutex, AppHandle, Emitter, State};

const PORT: u16 = 8787;

#[derive(Default)]
pub struct Remote(Mutex<Option<Server>>);

type Reply = Result<Option<Status>, String>;

#[tauri::command]
pub async fn remote_status(remote: State<'_, Remote>) -> Reply {
    Ok(remote.0.lock().await.as_ref().map(Server::status))
}

#[tauri::command]
pub async fn toggle_remote(app: AppHandle, remote: State<'_, Remote>) -> Reply {
    let mut current = remote.0.lock().await;
    if current.take().is_none() {
        let ip = lan_ip().map_err(|e| e.to_string())?;
        let server = Server::start(
            SocketAddr::new(ip, PORT),
            Arc::new(move |command| {
                let _ = app.emit("remote-command", command);
            }),
        )
        .await
        .map_err(|e| e.to_string())?;
        *current = Some(server);
    }
    Ok(current.as_ref().map(Server::status))
}

#[tauri::command]
pub async fn decide_pairing(remote: State<'_, Remote>, accept: bool) -> Reply {
    let current = remote.0.lock().await;
    if let Some(server) = current.as_ref() {
        server.decide(accept);
    }
    Ok(current.as_ref().map(Server::status))
}

#[tauri::command]
pub async fn new_pairing_code(remote: State<'_, Remote>) -> Reply {
    let current = remote.0.lock().await;
    if let Some(server) = current.as_ref() {
        server.new_code().map_err(|e| e.to_string())?;
    }
    Ok(current.as_ref().map(Server::status))
}