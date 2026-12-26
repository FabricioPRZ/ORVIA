use crate::{lock, Shared};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tokio::{sync::watch, time::timeout};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
}

pub type Handler = Arc<dyn Fn(Command) + Send + Sync>;

#[derive(Clone)]
struct Context {
    pairing: Shared,
    handler: Handler,
    alive: watch::Receiver<()>,
}

pub(crate) fn router(pairing: Shared, handler: Handler, alive: watch::Receiver<()>) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .with_state(Context { pairing, handler, alive })
}

async fn upgrade(ws: WebSocketUpgrade, State(ctx): State<Context>) -> Response {
    ws.max_message_size(256)
        .on_upgrade(move |socket| session(socket, ctx))
}

async fn session(mut socket: WebSocket, mut ctx: Context) {
    // El primer mensaje es el token: así no aparece en la URL
    let first = timeout(Duration::from_secs(5), socket.recv()).await;
    let Ok(Some(Ok(Message::Text(token)))) = first else {
        return;
    };
    if lock(&ctx.pairing).is_approved(token.as_str()) != Some(true) {
        return;
    }
    loop {
        tokio::select! {
            _ = ctx.alive.changed() => break,
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(command) = serde_json::from_str(text.as_str()) {
                        (ctx.handler)(command);
                    }
                }
                Some(Ok(_)) => {}
                _ => break,
            }
        }
    }
}