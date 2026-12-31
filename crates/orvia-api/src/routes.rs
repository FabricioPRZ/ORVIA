use crate::{Context, Media, ProfileAction, Tv};
use axum::{
    Json,
    extract::{Query, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use orvia_core::{Home, LEAGUES, text_ok};
use serde::Deserialize;
use std::sync::Arc;

type Failure = (StatusCode, String);

#[derive(Deserialize)]
pub(crate) struct Id {
    pub(crate) id: String,
}

#[derive(Deserialize)]
pub(crate) struct Launch {
    id: String,
    name: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct Owner {
    profile: Option<u64>,
}

#[derive(Deserialize)]
pub(crate) struct SceneId {
    id: Option<u64>,
}

#[derive(Deserialize)]
pub(crate) struct League {
    league: String,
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

pub(crate) async fn page() -> Html<&'static str> {
    Html(include_str!("page/index.html"))
}

pub(crate) async fn style() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], include_str!("page/page.css"))
}

pub(crate) async fn script() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("page/page.js"))
}

/// Icono y nombre al añadir el control a la pantalla de inicio del teléfono.
pub(crate) async fn icon() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/png")], include_bytes!("page/icon.png"))
}

pub(crate) async fn manifest() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/manifest+json")], include_str!("page/manifest.json"))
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
    Query(owner): Query<Owner>,
    Json(home): Json<Home>,
) -> Result<StatusCode, Failure> {
    run(ctx, move |tv| {
        home.validate()?;
        tv.save_home(home, owner.profile)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn launch(
    State(ctx): State<Context>,
    Json(app): Json<Launch>,
) -> Result<StatusCode, Failure> {
    let name = app.name.filter(|n| text_ok(n, 80));
    run(ctx, move |tv| tv.launch(&app.id, name)).await?;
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

/// Una orden sin respuesta.
async fn order(
    ctx: Context,
    task: impl FnOnce(Arc<dyn Tv>) -> Result<(), String> + Send + 'static,
) -> Result<StatusCode, Failure> {
    run(ctx, task).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn profiles(
    State(ctx): State<Context>,
    Json(action): Json<ProfileAction>,
) -> Result<StatusCode, Failure> {
    order(ctx, move |tv| {
        if let ProfileAction::Add(name) | ProfileAction::Rename { name, .. } = &action
            && !text_ok(name, 24) {
                return Err("el nombre admite 24 letras".into());
            }
        tv.edit_profiles(action)
    })
    .await
}

pub(crate) async fn scene(
    State(ctx): State<Context>,
    Json(scene): Json<SceneId>,
) -> Result<StatusCode, Failure> {
    order(ctx, move |tv| tv.set_scene(scene.id)).await
}

pub(crate) async fn clear_recents(State(ctx): State<Context>) -> Result<StatusCode, Failure> {
    order(ctx, |tv| tv.clear_recents()).await
}

pub(crate) async fn try_countdown(State(ctx): State<Context>) -> Result<StatusCode, Failure> {
    order(ctx, |tv| {
        tv.try_countdown();
        Ok(())
    })
    .await
}

pub(crate) async fn end_show(State(ctx): State<Context>) -> Result<StatusCode, Failure> {
    order(ctx, |tv| {
        tv.end_show();
        Ok(())
    })
    .await
}

pub(crate) async fn leagues() -> impl IntoResponse {
    let entry = |(id, name, sport): &(&str, &str, &str)| serde_json::json!({ "id": id, "name": name, "sport": sport });
    Json(LEAGUES.iter().map(entry).collect::<Vec<_>>())
}

/// Solo ligas de la lista: el teléfono no puede hacer que la TV pida otra dirección.
pub(crate) async fn teams(State(ctx): State<Context>, Query(q): Query<League>) -> Response {
    if !LEAGUES.iter().any(|l| l.0 == q.league) {
        return StatusCode::NOT_FOUND.into_response();
    }
    run(ctx, move |tv| tv.clubs(&q.league).map(Json)).await.into_response()
}
