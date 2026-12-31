use axum::body::Bytes;
use orvia_api::{Change, Input, Media, ProfileAction, Server, Tv, images::Wallpaper};
use orvia_core::Home;
use orvia_system::{feeds::Club, network::Wifi, programs::Program};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::watch,
};

struct Fake {
    dir: PathBuf,
    saved: Mutex<Option<Home>>,
    shown: Mutex<Vec<Bytes>>,
    changes: watch::Sender<()>,
}

impl Tv for Fake {
    fn input(&self, _: Input) {}
    fn state(&self) -> serde_json::Value {
        serde_json::json!({ "ok": true })
    }
    fn save_home(&self, home: Home, profile: Option<u64>) -> Result<(), String> {
        if profile.is_some_and(|p| p != 0) {
            return Err("otro perfil".into());
        }
        *self.saved.lock().unwrap() = Some(home);
        Ok(())
    }
    fn launch(&self, _: &str, _: Option<String>) -> Result<(), String> {
        Ok(())
    }
    fn edit_profiles(&self, _: ProfileAction) -> Result<(), String> {
        Ok(())
    }
    fn set_scene(&self, id: Option<u64>) -> Result<(), String> {
        id.map_or(Ok(()), |_| Err("no existe".into()))
    }
    fn clear_recents(&self) -> Result<(), String> {
        Ok(())
    }
    fn try_countdown(&self) {}
    fn show_photo(&self, photo: Bytes) {
        self.shown.lock().unwrap().push(photo);
    }
    fn shown(&self) -> Vec<Bytes> {
        self.shown.lock().unwrap().clone()
    }
    fn end_show(&self) {
        self.shown.lock().unwrap().clear();
    }
    fn clubs(&self, _: &str) -> Result<Vec<Club>, String> {
        Ok(vec![Club { id: "227".into(), name: "América".into() }])
    }
    fn wallpaper(&self) -> Wallpaper {
        Wallpaper::of_profile(&self.dir, 0)
    }
    fn media(&self, _: Media) {}
    fn sign_in(&self, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn show_ambient(&self) {}
    fn close_music(&self) {}
    fn programs(&self) -> Vec<Program> {
        vec![]
    }
    fn install(&self, _: &str) -> Result<(), String> {
        Err("no está en el catálogo".into())
    }
    fn networks(&self) -> Result<Vec<Wifi>, String> {
        Ok(vec![])
    }
    fn connect(&self, _: String, _: String) -> Result<(), String> {
        Ok(())
    }
    fn changed(&self, _: Change) {}
    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }
    fn images_dir(&self) -> PathBuf {
        self.dir.clone()
    }
}

async fn start(name: &str) -> (Server, Arc<Fake>) {
    let dir = std::env::temp_dir().join(format!("orvia-api-{name}-{}", std::process::id()));
    let fake =
        Arc::new(Fake { dir, saved: Mutex::default(), shown: Mutex::default(), changes: watch::channel(()).0 });
    (Server::start("127.0.0.1:0".parse().unwrap(), fake.clone()).await.unwrap(), fake)
}

async fn send(server: &Server, line: &str, host: &str, extra: &str, body: &[u8]) -> String {
    let mut stream = TcpStream::connect(server.addr()).await.unwrap();
    let head = format!(
        "{line} HTTP/1.1\r\nHost: {host}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(&[head.as_bytes(), body].concat()).await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    String::from_utf8_lossy(&response).into_owned()
}

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];

#[tokio::test]
async fn accepts_only_its_own_origin() {
    let (server, fake) = start("origin").await;
    let host = server.addr().to_string();
    let own = format!("Origin: http://{host}\r\n");
    let evil = "Origin: http://evil.example\r\n";
    let line = "POST /wallpaper";
    assert!(send(&server, line, &host, evil, JPEG).await.contains("403"));
    assert!(send(&server, line, &host, "", JPEG).await.contains("403"));
    assert!(!fake.dir.exists());
    assert!(send(&server, "GET /wallpaper", &host, "", b"").await.contains("image/jpeg"));
    assert!(send(&server, line, &host, &own, b"no").await.contains("415"));
    assert!(send(&server, line, &host, &own, JPEG).await.contains("204"));
    // Lecturas: sin Origin sí, con otro Host no (DNS rebinding)
    assert!(send(&server, "GET /api/state", &host, "", b"").await.contains("200 OK"));
    assert!(send(&server, "GET /api/state", "evil.example", "", b"").await.contains("403"));
    let ws = "Upgrade: websocket\r\n";
    assert!(send(&server, "GET /ws", &host, ws, b"").await.contains("403"));
    std::fs::remove_dir_all(&fake.dir).unwrap();
}

#[tokio::test]
async fn validates_home_and_manages_photos() {
    let (server, fake) = start("home").await;
    let host = server.addr().to_string();
    let own = format!("Origin: http://{host}\r\nContent-Type: application/json\r\n");
    let bad = br#"{"apps":[{"id":"x","name":"X","target":{"web":"file:///etc/passwd"}}]}"#;
    assert!(send(&server, "PUT /api/home", &host, &own, bad).await.contains("422"));
    assert!(fake.saved.lock().unwrap().is_none());
    let good = br#"{"apps":[],"widgets":["clock","photos"],"note":"hola"}"#;
    assert!(send(&server, "PUT /api/home", &host, &own, good).await.contains("204"));
    assert_eq!(fake.saved.lock().unwrap().as_ref().unwrap().note, "hola");

    for (path, body, status) in [
        ("/api/sign-in", r#"{"on":true}"#, "204"),
        ("/api/launch", r#"{"id":"cine"}"#, "204"),
        ("/api/launch", r#"{"id":"cine","name":"Cine"}"#, "204"),
        ("/api/profiles", r#"{"add":"Ana"}"#, "204"),
        ("/api/profiles", r#"{"add":""}"#, "422"),
        ("/api/profiles", r#"{"rename":{"id":1,"name":"Ana"}}"#, "204"),
        ("/api/profiles", r#"{"borra":1}"#, "422"),
        ("/api/scene", r#"{"id":null}"#, "204"),
        ("/api/scene", r#"{"id":5}"#, "422"),
        ("/api/countdown", "{}", "204"),
    ] {
        let line = format!("POST {path}");
        assert!(send(&server, &line, &host, &own, body.as_bytes()).await.contains(status), "{path} {body}");
        assert!(send(&server, &line, &host, "Content-Type: application/json\r\n", body.as_bytes()).await.contains("403"));
    }

    assert!(send(&server, "PUT /api/home?profile=3", &host, &own, good).await.contains("422"));
    assert!(send(&server, "GET /api/teams?league=soccer/mex.1", &host, "", b"").await.contains("227"));
    assert!(send(&server, "GET /api/teams?league=../x", &host, "", b"").await.contains("404"));

    let choose = "POST /api/wallpaper";
    assert!(send(&server, choose, &host, &own, br#"{"id":"../x"}"#).await.contains("404"));
    assert!(send(&server, choose, &host, &own, br#"{"id":"noche"}"#).await.contains("204"));
    assert!(fake.dir.join("wallpaper.jpg").exists());

    assert!(send(&server, "POST /photos", &host, &own, JPEG).await.contains("204"));
    assert!(send(&server, "POST /photos", &host, &own, JPEG).await.contains("204"));
    let ids = orvia_api::images::photos(&fake.dir);
    assert_eq!(ids.len(), 2);
    assert!(send(&server, &format!("GET /photos/{}", ids[0]), &host, "", b"").await.contains("image/jpeg"));
    assert!(send(&server, "GET /photos/..%2Fwallpaper", &host, "", b"").await.contains("400"));
    assert!(send(&server, &format!("DELETE /photos/{}", ids[0]), &host, &own, b"").await.contains("204"));
    assert_eq!(orvia_api::images::photos(&fake.dir).len(), 1);
    std::fs::remove_dir_all(&fake.dir).unwrap();
}

#[tokio::test]
async fn shows_photos_without_keeping_them() {
    let (server, fake) = start("show").await;
    let host = server.addr().to_string();
    let own = format!("Origin: http://{host}\r\n");
    assert!(send(&server, "POST /show", &host, &own, b"no").await.contains("415"));
    assert!(send(&server, "POST /show", &host, "", JPEG).await.contains("403"));
    for _ in 0..40 {
        assert!(send(&server, "POST /show", &host, &own, JPEG).await.contains("204"));
    }
    assert!(send(&server, "POST /show", &host, &own, JPEG).await.contains("507"));
    assert!(!fake.dir.exists());
    // Al guardarlas entran las que caben en el widget
    assert!(send(&server, "POST /api/show/keep", &host, &own, b"").await.ends_with("20"));
    assert_eq!(orvia_api::images::photos(&fake.dir).len(), 20);
    assert!(send(&server, "DELETE /api/show", &host, &own, b"").await.contains("204"));
    assert!(fake.shown.lock().unwrap().is_empty());
    std::fs::remove_dir_all(&fake.dir).unwrap();
}

#[test]
fn each_look_has_its_wallpaper() {
    let dir = std::env::temp_dir().join(format!("orvia-look-{}", std::process::id()));
    let scene = Wallpaper::of_scene(&dir, 0, 2, Some("noche".into()));
    let other = Wallpaper::of_profile(&dir, 5);
    assert_ne!(scene.bytes(), other.bytes()); // cada uno con su fondo incluido
    scene.save(JPEG).unwrap();
    assert_eq!(scene.bytes(), JPEG);
    assert_ne!(other.bytes(), JPEG);
    scene.remove();
    assert_ne!(scene.bytes(), JPEG);
    std::fs::remove_dir_all(dir).unwrap();
}
