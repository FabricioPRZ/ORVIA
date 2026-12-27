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

fn wallpaper_path(dir: &Path) -> PathBuf {
    dir.join("wallpaper.jpg")
}

/// La foto elegida o, si no hay, el primer fondo incluido.
pub fn wallpaper_bytes(dir: &Path) -> Vec<u8> {
    fs::read(wallpaper_path(dir)).unwrap_or_else(|_| PRESETS[0].2.to_vec())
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
fn store(ctx: &Context, path: &Path, body: &[u8], change: Change) -> StatusCode {
    if !body.starts_with(&[0xFF, 0xD8, 0xFF]) {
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
    image(wallpaper_bytes(&ctx.tv.images_dir()))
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
        Some(bytes) => store(&ctx, &wallpaper_path(&ctx.tv.images_dir()), bytes, Change::Wallpaper),
        None => StatusCode::NOT_FOUND,
    }
}

pub(crate) async fn set_wallpaper(State(ctx): State<Context>, body: Bytes) -> StatusCode {
    store(&ctx, &wallpaper_path(&ctx.tv.images_dir()), &body, Change::Wallpaper)
}

pub(crate) async fn list(State(ctx): State<Context>) -> Json<Vec<u64>> {
    Json(photos(&ctx.tv.images_dir()))
}

pub(crate) async fn photo(State(ctx): State<Context>, UrlPath(id): UrlPath<u64>) -> Response {
    jpeg(&photo_path(&ctx.tv.images_dir(), id))
}

pub(crate) async fn add(State(ctx): State<Context>, body: Bytes) -> StatusCode {
    let dir = ctx.tv.images_dir();
    let ids = photos(&dir);
    if ids.len() >= MAX_PHOTOS {
        return StatusCode::INSUFFICIENT_STORAGE;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let id = now.max(ids.last().map_or(0, |last| last + 1));
    store(&ctx, &photo_path(&dir, id), &body, Change::Photos)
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
