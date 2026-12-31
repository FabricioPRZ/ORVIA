use crate::{Change, Context, routes::Id};
use axum::{
    Json,
    body::Bytes,
    extract::{Path as UrlPath, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Fondos incluidos, dibujados por código para ORVIA. El primero es el inicial.
const PRESETS: &[(&str, &str, &[u8])] = &[
    ("amanecer", "Amanecer", include_bytes!("wallpapers/amanecer.jpg")),
    ("costa", "Costa", include_bytes!("wallpapers/costa.jpg")),
    ("bosque", "Bosque", include_bytes!("wallpapers/bosque.jpg")),
    ("dunas", "Dunas", include_bytes!("wallpapers/dunas.jpg")),
    ("aurora", "Aurora", include_bytes!("wallpapers/aurora.jpg")),
    ("noche", "Noche", include_bytes!("wallpapers/noche.jpg")),
];
const MAX_PHOTOS: usize = 20;

const MAX_SHOWN: usize = 40;

/// Dónde está el fondo que toca ahora, según el perfil y la escena.
#[derive(Debug, Clone, PartialEq)]
pub struct Wallpaper {
    pub path: PathBuf,
    /// Fondo incluido que se usa si el archivo no existe.
    pub preset: Option<String>,
}

impl Wallpaper {
    /// El primer perfil conserva el nombre de siempre.
    pub fn of_profile(dir: &Path, profile: u64) -> Self {
        let name = if profile == 0 { "wallpaper.jpg".into() } else { format!("wallpaper-{profile}.jpg") };
        Self { path: dir.join(name), preset: None }
    }

    pub fn of_scene(dir: &Path, profile: u64, scene: u64, preset: Option<String>) -> Self {
        Self { path: dir.join("scenes").join(format!("{profile}-{scene}.jpg")), preset }
    }

    /// La foto elegida o, si no hay, un fondo incluido.
    pub fn bytes(&self) -> Vec<u8> {
        let included = || self.preset.as_deref().and_then(find).unwrap_or(PRESETS[0].2).to_vec();
        fs::read(&self.path).unwrap_or_else(|_| included())
    }

    pub fn save(&self, bytes: &[u8]) -> io::Result<()> {
        save(&self.path, bytes)
    }

    pub fn remove(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn photo_path(dir: &Path, id: u64) -> PathBuf {
    dir.join("photos").join(format!("{id}.jpg"))
}

/// De la más antigua a la más nueva.
pub fn photos(dir: &Path) -> Vec<u64> {
    let mut ids: Vec<u64> = fs::read_dir(dir.join("photos"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".jpg")?.parse().ok())
        .collect();
    ids.sort_unstable();
    ids
}

fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

/// El teléfono convierte la foto a JPEG antes de enviarla.
fn is_jpeg(body: &[u8]) -> bool {
    body.starts_with(&[0xFF, 0xD8, 0xFF])
}

fn store(ctx: &Context, path: &Path, body: &[u8], change: Change) -> StatusCode {
    if !is_jpeg(body) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE;
    }
    match save(path, body) {
        Ok(()) => {
            ctx.tv.changed(change);
            StatusCode::NO_CONTENT
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn image(bytes: impl IntoResponse) -> Response {
    // `bytes` trae su propio tipo genérico: el de la tupla exterior gana
    ([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response()
}

fn jpeg(path: &Path) -> Response {
    match fs::read(path) {
        Ok(bytes) => image(bytes),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

pub(crate) async fn wallpaper(State(ctx): State<Context>) -> Response {
    image(ctx.tv.wallpaper().bytes())
}

pub(crate) async fn presets() -> Json<Vec<serde_json::Value>> {
    let entry = |(id, name, _): &(&str, &str, &[u8])| serde_json::json!({ "id": id, "name": name });
    Json(PRESETS.iter().map(entry).collect())
}

fn find(id: &str) -> Option<&'static [u8]> {
    PRESETS.iter().find(|p| p.0 == id).map(|p| p.2)
}

pub(crate) async fn preset(UrlPath(id): UrlPath<String>) -> Response {
    find(&id).map_or_else(|| StatusCode::NOT_FOUND.into_response(), image)
}

pub(crate) async fn choose(State(ctx): State<Context>, Json(choice): Json<Id>) -> StatusCode {
    match find(&choice.id) {
        Some(bytes) => store(&ctx, &ctx.tv.wallpaper().path, bytes, Change::Wallpaper),
        None => StatusCode::NOT_FOUND,
    }
}

pub(crate) async fn set_wallpaper(State(ctx): State<Context>, body: Bytes) -> StatusCode {
    store(&ctx, &ctx.tv.wallpaper().path, &body, Change::Wallpaper)
}

pub(crate) async fn list(State(ctx): State<Context>) -> Json<Vec<u64>> {
    Json(photos(&ctx.tv.images_dir()))
}

pub(crate) async fn photo(State(ctx): State<Context>, UrlPath(id): UrlPath<u64>) -> Response {
    jpeg(&photo_path(&ctx.tv.images_dir(), id))
}

/// Sitio para una foto nueva, si cabe.
fn free_photo(dir: &Path) -> Option<PathBuf> {
    let ids = photos(dir);
    if ids.len() >= MAX_PHOTOS {
        return None;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    Some(photo_path(dir, now.max(ids.last().map_or(0, |last| last + 1))))
}

pub(crate) async fn add(State(ctx): State<Context>, body: Bytes) -> StatusCode {
    match free_photo(&ctx.tv.images_dir()) {
        Some(path) => store(&ctx, &path, &body, Change::Photos),
        None => StatusCode::INSUFFICIENT_STORAGE,
    }
}

/// Fotos que se están viendo en la TV: viven en memoria hasta que se cierran.
pub(crate) async fn show(State(ctx): State<Context>, body: Bytes) -> StatusCode {
    if !is_jpeg(&body) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE;
    }
    if ctx.tv.shown().len() >= MAX_SHOWN {
        return StatusCode::INSUFFICIENT_STORAGE;
    }
    let done = tokio::task::spawn_blocking(move || ctx.tv.show_photo(body)).await;
    if done.is_ok() { StatusCode::NO_CONTENT } else { StatusCode::INTERNAL_SERVER_ERROR }
}

/// Guarda en el widget de fotos lo que se está viendo; responde cuántas cupieron.
pub(crate) async fn keep_shown(State(ctx): State<Context>) -> Result<Json<usize>, StatusCode> {
    let dir = ctx.tv.images_dir();
    let mut kept = 0;
    for photo in ctx.tv.shown() {
        let Some(path) = free_photo(&dir) else { break };
        save(&path, &photo).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        kept += 1;
    }
    ctx.tv.changed(Change::Photos);
    Ok(Json(kept))
}

pub(crate) async fn remove(State(ctx): State<Context>, UrlPath(id): UrlPath<u64>) -> StatusCode {
    match fs::remove_file(photo_path(&ctx.tv.images_dir(), id)) {
        Ok(()) => {
            ctx.tv.changed(Change::Photos);
            StatusCode::NO_CONTENT
        }
        Err(_) => StatusCode::NOT_FOUND,
    }
}
