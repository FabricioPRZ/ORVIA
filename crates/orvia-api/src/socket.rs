use crate::{Context, Input};
use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub(crate) async fn upgrade(ws: WebSocketUpgrade, State(ctx): State<Context>) -> Response {
    ws.max_message_size(4096).on_upgrade(move |socket| session(socket, ctx))
}

/// Cuenta el teléfono mientras dure su conexión.
struct Phone(Arc<AtomicUsize>);

impl Phone {
    fn new(count: Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::Relaxed);
        Self(count)
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn session(mut socket: WebSocket, mut ctx: Context) {
    let _phone = Phone::new(ctx.phones.clone());
    let mut changes = ctx.tv.changes();
    loop {
        tokio::select! {
            _ = ctx.alive.changed() => break,
            changed = changes.changed() => {
                if changed.is_err() || socket.send(Message::text("changed")).await.is_err() {
                    break;
                }
            }
            message = socket.recv() => match message {
                // El teléfono comprueba así que la conexión sigue viva
                Some(Ok(Message::Text(text))) if text.as_str() == "ping" => {
                    if socket.send(Message::text("pong")).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(input) = serde_json::from_str::<Input>(text.as_str()) {
                        ctx.tv.input(input);
                    }
                }
                Some(Ok(_)) => {}
                _ => break,
            }
        }
    }
}
