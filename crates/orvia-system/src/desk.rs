//! El navegador tal cual en Windows: sus ventanas y su reproductor, por fuera y sin tocar la página.
use crate::browser::{Media, Playing};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Player,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, WAIT_OBJECT_0, WPARAM},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, FindWindowExW, GetWindowTextW, GetWindowThreadProcessId, HWND_MESSAGE, IsWindowVisible, PostMessageW,
            SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindowAsync, WM_CLOSE,
        },
    },
    core::{BOOL, PCWSTR, PWSTR, w},
};

/// Proceso principal del navegador que usa este perfil. Chromium crea una ventana invisible con la
/// carpeta por título: con ella evita abrirse dos veces en el mismo perfil.
fn browser_of(profile: &Path) -> Option<u32> {
    let title: Vec<u16> = profile.as_os_str().encode_wide().chain([0]).collect();
    let mut pid = 0;
    // SAFETY: las cadenas terminan en cero y viven durante las dos llamadas
    unsafe {
        let window =
            FindWindowExW(Some(HWND_MESSAGE), None, w!("Chrome_MessageWindow"), PCWSTR(title.as_ptr())).ok()?;
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    (pid != 0).then_some(pid)
}

/// Programa de un proceso, en minúsculas y sin extensión: `brave`, `chrome`, `msedge`.
fn program(pid: u32) -> Option<String> {
    let mut path = [0; 1024];
    let mut length = path.len() as u32;
    // SAFETY: `length` es el tamaño de `path`, y el proceso se cierra con el identificador abierto aquí
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        read.ok()?;
    }
    let path = PathBuf::from(String::from_utf16_lossy(&path[..length as usize]));
    Some(path.file_stem()?.to_string_lossy().to_lowercase())
}

/// Si hay abierto otro perfil del mismo navegador, de ORVIA o de quien use el equipo.
fn has_company(own: u32, name: &str) -> bool {
    let mut last = None;
    loop {
        let mut pid = 0;
        // SAFETY: recorre las ventanas invisibles y solo pregunta de qué proceso son
        unsafe {
            let Ok(window) = FindWindowExW(Some(HWND_MESSAGE), last, w!("Chrome_MessageWindow"), None) else {
                return false;
            };
            GetWindowThreadProcessId(window, Some(&mut pid));
            last = Some(window);
        }
        if pid != own && program(pid).as_deref() == Some(name) {
            return true;
        }
    }
}

fn title_of(window: HWND) -> String {
    let mut text = [0; 512];
    // SAFETY: Windows escribe como mucho lo que mide `text`
    let length = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

/// Ventanas a la vista o minimizadas de un proceso.
fn windows_of(pid: u32) -> Vec<HWND> {
    struct Search {
        pid: u32,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` es el puntero que pasa `windows_of`, vivo mientras dura EnumWindows
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut pid = 0;
        // SAFETY: solo consulta la ventana que da el sistema
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut pid));
            if pid == search.pid && IsWindowVisible(window).as_bool() {
                search.found.push(window);
            }
        }
        true.into()
    }
    let mut search = Search { pid, found: Vec::new() };
    // SAFETY: ver `visit`
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
    search.found
}

/// Cierra el navegador de este perfil como si se pulsara su X y espera a que termine: hasta entonces
/// no ha guardado las cookies, y la sesión recién iniciada se perdería.
pub(crate) fn close_profile(profile: &Path, limit: Duration) {
    let Some(pid) = browser_of(profile) else { return };
    // SAFETY: el proceso se cierra con el mismo identificador que se abrió aquí
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) else { return };
        let start = Instant::now();
        let mut ended = false;
        while !ended && start.elapsed() < limit {
            // Se repite por si la ventana estaba apareciendo
            for window in windows_of(pid) {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            ended = WaitForSingleObject(process, 1500) == WAIT_OBJECT_0;
        }
        if !ended {
            tracing::warn!("el navegador no se cerró a tiempo");
            let _ = TerminateProcess(process, 1);
            WaitForSingleObject(process, 3000);
        }
        let _ = CloseHandle(process);
    }
}

pub(crate) struct Resident {
    profile: PathBuf,
    /// Título y su portada ya convertida.
    art: Mutex<(String, String)>,
    /// Última canción que se supo que era de este perfil.
    last: Mutex<String>,
}

impl Resident {
    pub fn new(profile: PathBuf) -> Arc<Self> {
        Arc::new(Self { profile, art: Mutex::default(), last: Mutex::default() })
    }

    pub fn hide(&self, hidden: bool) {
        let Some(pid) = browser_of(&self.profile) else { return };
        for window in windows_of(pid) {
            // SAFETY: solo cambia el estado de una ventana del navegador que abrió ORVIA
            unsafe {
                let _ = ShowWindowAsync(window, if hidden { SW_MINIMIZE } else { SW_RESTORE });
                if !hidden {
                    let _ = SetForegroundWindow(window);
                }
            }
        }
    }

    /// Reproductor de este perfil. Windows solo dice de qué navegador es cada uno, no de qué perfil: si
    /// hay otro abierto, se reconoce por la canción, que las páginas de música ponen en su título.
    fn player(&self) -> windows::core::Result<Option<Player>> {
        let Some(pid) = browser_of(&self.profile) else { return Ok(None) };
        let Some(name) = program(pid) else { return Ok(None) };
        let shared = has_company(pid, &name);
        let titles: Vec<String> = windows_of(pid).into_iter().map(title_of).collect();
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        let mut paused = None; // al pausar, algunas páginas quitan la canción del título
        for session in Manager::RequestAsync()?.get()?.GetSessions()? {
            if !session.SourceAppUserModelId()?.to_string().to_lowercase().contains(&name) {
                continue;
            }
            if !shared {
                return Ok(Some(session));
            }
            let song = session.TryGetMediaPropertiesAsync()?.get()?.Title()?.to_string();
            if song.is_empty() {
                continue;
            }
            if titles.iter().any(|title| title.contains(&song)) {
                *last = song;
                return Ok(Some(session));
            }
            if song == *last {
                paused = Some(session);
            }
        }
        Ok(paused)
    }

    pub fn playing(&self) -> Option<Playing> {
        apart(|| self.try_playing().ok().flatten())
    }

    fn try_playing(&self) -> windows::core::Result<Option<Playing>> {
        let Some(player) = self.player()? else { return Ok(None) };
        let info = player.TryGetMediaPropertiesAsync()?.get()?;
        let title = info.Title()?.to_string();
        if title.is_empty() {
            return Ok(None);
        }
        let artist = info.Artist()?.to_string();
        let playing = player.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
        let mut art = self.art.lock().unwrap_or_else(|e| e.into_inner());
        let song = format!("{title}\n{artist}");
        if art.0 != song {
            // La portada llega algo después que el título: sin ella, se vuelve a pedir
            match artwork(&info) {
                Ok(image) => *art = (song, image),
                Err(_) => *art = Default::default(),
            }
        }
        Ok(Some(Playing { title, artist, artwork: art.1.clone(), playing }))
    }

    /// Falso si no hay nada que manejar.
    pub fn media(&self, action: Media) -> bool {
        apart(|| {
            let Ok(Some(player)) = self.player() else { return false };
            let sent = match action {
                Media::Toggle => player.TryTogglePlayPauseAsync(),
                Media::Pause => player.TryPauseAsync(),
                Media::Next => player.TrySkipNextAsync(),
                Media::Previous => player.TrySkipPreviousAsync(),
            };
            sent.and_then(|done| done.get()).unwrap_or(false)
        })
    }
}

/// Estas funciones de Windows esperan una respuesta, y en el hilo de la interfaz podrían bloquearse.
fn apart<T: Send + Default>(work: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| scope.spawn(work).join().unwrap_or_default())
}

fn artwork(
    info: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> windows::core::Result<String> {
    let stream = info.Thumbnail()?.OpenReadAsync()?.get()?;
    let size = stream.Size()?.min(4 << 20) as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    let mut image = vec![0; reader.LoadAsync(size)?.get()? as usize];
    reader.ReadBytes(&mut image)?;
    let kind = if image.starts_with(b"\xff\xd8") { "jpeg" } else { "png" };
    Ok(format!("data:image/{kind};base64,{}", STANDARD.encode(image)))
}

/// Identificadores de todos los reproductores, para las pruebas.
#[cfg(test)]
pub(crate) fn players() -> Vec<String> {
    let all = || -> windows::core::Result<Vec<String>> {
        Manager::RequestAsync()?
            .get()?
            .GetSessions()?
            .into_iter()
            .map(|s| Ok(s.SourceAppUserModelId()?.to_string()))
            .collect()
    };
    apart(|| all().unwrap_or_else(|e| vec![format!("error: {e}")]))
}
