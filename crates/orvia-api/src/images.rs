use crate::{Change, Context};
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
const MAX_PHOTOS: usize = 20;

pub fn wallpaper_path(dir: &Path) -> PathBuf {
    dir.join("wallpaper.jpg")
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

fn jpeg(path: &Path) -> Response {
    match fs::read(path) {
        Ok(bytes) => ([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

pub(crate) async fn wallpaper(State(ctx): State<Context>) -> Response {
    jpeg(&wallpaper_path(&ctx.tv.images_dir()))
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
