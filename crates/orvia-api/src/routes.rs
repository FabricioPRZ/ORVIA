use crate::{Context, Media, Tv};
use axum::{
    Json,
    extract::State,
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use orvia_core::Home;
use serde::Deserialize;
use std::sync::Arc;

type Failure = (StatusCode, String);

#[derive(Deserialize)]
pub(crate) struct Id {
    pub(crate) id: String,
}

#[derive(Deserialize)]
pub(crate) struct MediaAction {
    action: Media,
}

#[derive(Deserialize)]
pub(crate) struct Credentials {
    ssid: String,
    password: String,
}

#[derive(Deserialize)]
pub(crate) struct Switch {
    on: bool,
}

#[derive(Deserialize)]
pub(crate) struct Delay {
    minutes: Option<u32>,
}

#[derive(Deserialize)]
pub(crate) struct Options {
    options: Vec<String>,
}

pub(crate) async fn page() -> Html<&'static str> {
    Html(include_str!("page/index.html"))
}

pub(crate) async fn style() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], include_str!("page/page.css"))
}

pub(crate) async fn script() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("page/page.js"))
}

/// Los programas externos y la base de datos bloquean: fuera del hilo del servidor.
async fn run<T: Send + 'static>(
    ctx: Context,
    task: impl FnOnce(Arc<dyn Tv>) -> Result<T, String> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(move || task(ctx.tv))
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "error interno".into()))?
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
}

pub(crate) async fn state(State(ctx): State<Context>) -> Response {
    run(ctx, |tv| Ok(Json(tv.state()))).await.into_response()
}

pub(crate) async fn save_home(
    State(ctx): State<Context>,
    Json(home): Json<Home>,
) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| {
        home.validate()?;
        tv.save_home(home)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn launch(
    State(ctx): State<Context>,
    Json(app): Json<Id>,
) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| tv.launch(&app.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn media(State(ctx): State<Context>, Json(m): Json<MediaAction>) -> StatusCode {
    ctx.tv.media(m.action);
    StatusCode::NO_CONTENT
}

pub(crate) async fn sign_in(State(ctx): State<Context>, Json(s): Json<Switch>) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| tv.sign_in(s.on)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn power(State(ctx): State<Context>, Json(d): Json<Delay>) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| match d.minutes {
        Some(m) if m > 600 => Err("como máximo, 10 horas".into()),
        minutes => tv.power_off(minutes),
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn spin(State(ctx): State<Context>, Json(s): Json<Options>) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| {
        let fits = |text: &String| !text.trim().is_empty() && text.chars().count() <= 40;
        if !(2..=20).contains(&s.options.len()) || !s.options.iter().all(fits) {
            return Err("Escribe de 2 a 20 opciones, de hasta 40 letras".into());
        }
        tv.spin(s.options);
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn ambient(State(ctx): State<Context>) -> Result<StatusCode, Failure> {
    run(ctx, |tv| {
        tv.show_ambient();
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn close_music(State(ctx): State<Context>) -> Result<StatusCode, Failure> {
    run(ctx, |tv| {
        tv.close_music();
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn programs(State(ctx): State<Context>) -> Response {
    run(ctx, |tv| Ok(Json(tv.programs()))).await.into_response()
}

pub(crate) async fn install(
    State(ctx): State<Context>,
    Json(app): Json<Id>,
) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| tv.install(&app.id)).await?;
    Ok(StatusCode::ACCEPTED)
}

pub(crate) async fn networks(State(ctx): State<Context>) -> Response {
    run(ctx, |tv| tv.networks().map(Json)).await.into_response()
}

pub(crate) async fn connect(
    State(ctx): State<Context>,
    Json(c): Json<Credentials>,
) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| tv.connect(c.ssid, c.password)).await?;
    Ok(StatusCode::ACCEPTED)
}
