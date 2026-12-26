use crate::{Command, Context, same_origin};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use std::{fs, path::Path};

pub(crate) const MAX_BYTES: usize = 8 * 1024 * 1024;

fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

pub(crate) async fn upload(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    if !same_origin(&headers, &ctx.host) {
        return StatusCode::FORBIDDEN;
    }
    // El teléfono convierte la foto a JPEG antes de enviarla
    if !body.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE;
    }
    match save(&ctx.wallpaper, &body) {
        Ok(()) => {
            (ctx.handler)(Command::Wallpaper);
            StatusCode::NO_CONTENT
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use crate::Server;
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    async fn post(server: &Server, origin: &str) -> String {
        let mut stream = TcpStream::connect(server.addr()).await.unwrap();
        let mut request = format!(
            "POST /wallpaper HTTP/1.1\r\nHost: {}\r\nOrigin: {origin}\r\nContent-Length: 3\r\nConnection: close\r\n\r\n",
            server.addr()
        )
        .into_bytes();
        request.extend([0xFF, 0xD8, 0xFF]);
        stream.write_all(&request).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    }

    #[tokio::test]
    async fn accepts_only_its_own_origin() {
        let path = std::env::temp_dir().join(format!("orvia-wall-{}", std::process::id()));
        let server = Server::start("127.0.0.1:0".parse().unwrap(), path.clone(), Arc::new(|_| {}))
            .await
            .unwrap();
        assert!(post(&server, "http://evil.example").await.contains("403"));
        assert!(!path.exists());
        assert!(post(&server, &server.url()).await.contains("204"));
        assert!(path.exists());
        std::fs::remove_file(path).unwrap();
    }
}
