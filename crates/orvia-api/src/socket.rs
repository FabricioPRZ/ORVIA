use crate::{Context, same_origin};
use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
    Wallpaper,
}

pub type Handler = Arc<dyn Fn(Command) + Send + Sync>;

pub(crate) async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(ctx): State<Context>,
) -> Response {
    if !same_origin(&headers, &ctx.host) {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(256)
        .on_upgrade(move |socket| session(socket, ctx))
}

async fn session(mut socket: WebSocket, mut ctx: Context) {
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
