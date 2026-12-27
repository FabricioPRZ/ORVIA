//! Ratón y teclado del sistema, para manejar con el teléfono los programas que no son web.
//! En Linux usa `uinput`, que funciona igual en X11 y Wayland; el paquete .deb da el permiso.
use crate::browser::Input;
use std::sync::{Mutex, mpsc};

pub struct Native(Mutex<Option<mpsc::Sender<Input>>>);

impl Default for Native {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl Native {
    /// Prepara el dispositivo. Falso si falta el permiso del sistema.
    pub fn ready(&self) -> bool {
        let mut sender = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if sender.is_some() {
            return true;
        }
        let (tx, rx) = mpsc::channel::<Input>();
        let (ok, started) = mpsc::channel();
        // El dispositivo vive en su hilo: en macOS no puede cambiar de uno a otro
        std::thread::spawn(move || match device::Device::open() {
            Ok(mut device) => {
                let _ = ok.send(true);
                for input in rx {
                    device.send(input);
                }
            }
            Err(e) => {
                tracing::warn!("control de programas: {e}");
                let _ = ok.send(false);
            }
        });
        let ready = started.recv().unwrap_or(false);
        if ready {
            *sender = Some(tx);
        }
        ready
    }

    pub fn send(&self, input: Input) {
        if self.ready()
            && let Some(tx) = &*self.0.lock().unwrap_or_else(|e| e.into_inner()) {
                let _ = tx.send(input);
            }
    }
}

/// Volumen del equipo. En Linux no necesita permisos: usa PipeWire o PulseAudio.
#[cfg(target_os = "linux")]
pub fn volume(input: &Input) {
    use crate::process::command;
    let (wpctl, pactl): (&[&str], &[&str]) = match input {
        Input::VolumeUp => (
            &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"],
            &["set-sink-volume", "@DEFAULT_SINK@", "+5%"],
        ),
        Input::VolumeDown => (
            &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"],
            &["set-sink-volume", "@DEFAULT_SINK@", "-5%"],
        ),
        _ => (
            &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"],
            &["set-sink-mute", "@DEFAULT_SINK@", "toggle"],
        ),
    };
    if !command("wpctl").args(wpctl).status().is_ok_and(|s| s.success()) {
        let _ = command("pactl").args(pactl).status();
    }
}

fn step(value: f64, max: f64) -> i32 {
    if value.is_finite() { value.clamp(-max, max).round() as i32 } else { 0 }
}

#[cfg(target_os = "linux")]
mod device {
    use super::{Input, step};
    use std::{
        fs::{File, OpenOptions},
        io::{self, Write},
        os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
        time::Duration,
    };

    // linux/uinput.h y linux/input-event-codes.h
    const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
    const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
    const UI_SET_RELBIT: libc::c_ulong = 0x4004_5566;
    const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
    const UI_DEV_CREATE: libc::c_ulong = 0x5501;
    const EV_SYN: u16 = 0;
    const EV_KEY: u16 = 1;
    const EV_REL: u16 = 2;
    const REL_X: u16 = 0;
    const REL_Y: u16 = 1;
    const REL_WHEEL: u16 = 8;
    const BTN_LEFT: u16 = 0x110;
    const SHIFT: u16 = 42;
    const ALTGR: u16 = 100;
    const CTRL: u16 = 29;
    const ALT: u16 = 56;

    #[repr(C)]
    struct Setup {
        bus: u16,
        vendor: u16,
        product: u16,
        version: u16,
        name: [u8; 80],
        ff_effects_max: u32,
    }

    pub struct Device {
        file: File,
        layout: Layout,
        /// Fracciones de rueda pendientes: un paso equivale a unos 60 píxeles.
        wheel: f64,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub(super) enum Layout {
        Us,
        Spain,
        Latam,
    }

    fn layout() -> Layout {
        let text = std::fs::read_to_string("/etc/default/keyboard")
            .or_else(|_| std::fs::read_to_string("/etc/vconsole.conf"))
            .unwrap_or_default();
        if text.contains("latam") || text.contains("la-latin1") {
            Layout::Latam
        } else if text.contains("LAYOUT=\"es") || text.contains("LAYOUT=es") || text.contains("KEYMAP=es") {
            Layout::Spain
        } else {
            Layout::Us
        }
    }

    /// Tecla y modificador que escriben un carácter.
    pub(super) fn keys(c: char, layout: Layout) -> Option<(u16, Option<u16>)> {
        const ROWS: [(&str, u16); 3] = [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)];
        let lower = c.to_lowercase().next()?;
        let plain = match lower {
            'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u',
            'ñ' if layout == Layout::Us => 'n',
            other => other,
        };
        let shift = c.is_uppercase().then_some(SHIFT);
        for (row, first) in ROWS {
            if let Some(i) = row.find(plain) {
                return Some((first + i as u16, shift));
            }
        }
        let us = layout == Layout::Us;
        Some(match plain {
            ' ' => (57, None),
            '0' => (11, None),
            '1'..='9' => (plain as u16 - '1' as u16 + 2, None),
            '.' => (52, None),
            ',' => (51, None),
            '!' => (2, Some(SHIFT)),
            'ñ' => (39, shift),
            '@' => match layout {
                Layout::Us => (3, Some(SHIFT)),
                Layout::Spain => (3, Some(ALTGR)),
                Layout::Latam => (16, Some(ALTGR)),
            },
            '#' => (4, Some(if layout == Layout::Spain { ALTGR } else { SHIFT })),
            '$' => (5, Some(SHIFT)),
            '%' => (6, Some(SHIFT)),
            '"' => (if us { 40 } else { 3 }, Some(SHIFT)),
            '(' => (if us { 10 } else { 9 }, Some(SHIFT)),
            ')' => (if us { 11 } else { 10 }, Some(SHIFT)),
            '*' => (if us { 9 } else { 27 }, Some(SHIFT)),
            '<' if us => (51, Some(SHIFT)),
            '<' => (86, None),
            '>' => (if us { 52 } else { 86 }, Some(SHIFT)),
            '[' => match layout {
                Layout::Us => (26, None),
                Layout::Spain => (26, Some(ALTGR)),
                Layout::Latam => (40, Some(SHIFT)),
            },
            ']' => match layout {
                Layout::Us => (27, None),
                Layout::Spain => (27, Some(ALTGR)),
                Layout::Latam => (43, Some(SHIFT)),
            },
            '{' => match layout {
                Layout::Us => (26, Some(SHIFT)),
                Layout::Spain => (40, Some(ALTGR)),
                Layout::Latam => (40, None),
            },
            '}' => match layout {
                Layout::Us => (27, Some(SHIFT)),
                Layout::Spain => (43, Some(ALTGR)),
                Layout::Latam => (43, None),
            },
            '\\' => match layout {
                Layout::Us => (43, None),
                Layout::Spain => (41, Some(ALTGR)),
                Layout::Latam => (12, Some(ALTGR)),
            },
            '|' => match layout {
                Layout::Us => (43, Some(SHIFT)),
                Layout::Spain => (2, Some(ALTGR)),
                Layout::Latam => (41, None),
            },
            '~' => match layout {
                Layout::Us => (41, Some(SHIFT)),
                Layout::Spain => (5, Some(ALTGR)),
                Layout::Latam => (27, Some(ALTGR)),
            },
            '^' => match layout {
                Layout::Us => (7, Some(SHIFT)),
                Layout::Spain => (26, Some(SHIFT)),
                Layout::Latam => (40, Some(ALTGR)),
            },
            '`' => match layout {
                Layout::Us => (41, None),
                Layout::Spain => (26, None),
                Layout::Latam => (43, Some(ALTGR)),
            },
            '-' => (if us { 12 } else { 53 }, None),
            '_' => (if us { 12 } else { 53 }, Some(SHIFT)),
            '/' if us => (53, None),
            '/' => (8, Some(SHIFT)),
            ':' => (if us { 39 } else { 52 }, Some(SHIFT)),
            ';' if us => (39, None),
            ';' => (51, Some(SHIFT)),
            '?' => (if us { 53 } else { 12 }, Some(SHIFT)),
            '\'' => (if us { 40 } else { 12 }, None),
            '=' if us => (13, None),
            '=' => (11, Some(SHIFT)),
            '&' => (if us { 8 } else { 7 }, Some(SHIFT)),
            '+' if us => (13, Some(SHIFT)),
            '+' => (27, None),
            _ => return None,
        })
    }

    impl Device {
        pub fn open() -> io::Result<Self> {
            let file = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open("/dev/uinput")?;
            let fd = file.as_raw_fd();
            let check = |code: libc::c_int| if code < 0 { Err(io::Error::last_os_error()) } else { Ok(()) };
            let mut name = [0; 80];
            name[..12].copy_from_slice(b"ORVIA Remote");
            let setup =
                Setup { bus: 3, vendor: 0x4f52, product: 1, version: 1, name, ff_effects_max: 0 };
            // SAFETY: `fd` está abierto y cada ioctl recibe el tipo que define linux/uinput.h
            unsafe {
                for event in [EV_KEY, EV_REL] {
                    check(libc::ioctl(fd, UI_SET_EVBIT as _, libc::c_int::from(event)))?;
                }
                for key in (1..=127).chain([BTN_LEFT, BTN_LEFT + 1]) {
                    check(libc::ioctl(fd, UI_SET_KEYBIT as _, libc::c_int::from(key)))?;
                }
                for axis in [REL_X, REL_Y, REL_WHEEL] {
                    check(libc::ioctl(fd, UI_SET_RELBIT as _, libc::c_int::from(axis)))?;
                }
                check(libc::ioctl(fd, UI_DEV_SETUP as _, &setup))?;
                check(libc::ioctl(fd, UI_DEV_CREATE as _))?;
            }
            // El escritorio tarda un momento en reconocer el dispositivo
            std::thread::sleep(Duration::from_millis(400));
            Ok(Self { file, layout: layout(), wheel: 0.0 })
        }

        fn emit(&mut self, events: &[(u16, u16, i32)]) {
            for &(type_, code, value) in events.iter().chain([&(EV_SYN, 0, 0)]) {
                let event = libc::input_event {
                    time: libc::timeval { tv_sec: 0, tv_usec: 0 },
                    type_,
                    code,
                    value,
                };
                // SAFETY: `input_event` es repr(C), sin relleno, y vive durante la lectura
                let bytes = unsafe {
                    std::slice::from_raw_parts((&raw const event).cast::<u8>(), size_of_val(&event))
                };
                if let Err(e) = self.file.write_all(bytes) {
                    tracing::warn!("uinput: {e}");
                }
            }
        }

        fn tap(&mut self, key: u16, modifier: Option<u16>) {
            if let Some(m) = modifier {
                self.emit(&[(EV_KEY, m, 1)]);
            }
            self.emit(&[(EV_KEY, key, 1)]);
            std::thread::sleep(Duration::from_millis(8));
            self.emit(&[(EV_KEY, key, 0)]);
            if let Some(m) = modifier {
                self.emit(&[(EV_KEY, m, 0)]);
            }
        }

        pub fn send(&mut self, input: Input) {
            match input {
                Input::Up => self.tap(103, None),
                Input::Down => self.tap(108, None),
                Input::Left => self.tap(105, None),
                Input::Right => self.tap(106, None),
                Input::Select => self.tap(28, None),
                Input::Back | Input::Escape => self.tap(1, None),
                Input::PageBack => self.tap(105, Some(ALT)),
                Input::CloseTab => self.tap(17, Some(CTRL)),
                Input::Play => self.tap(57, None),
                Input::Backspace => self.tap(14, None),
                Input::Click => self.tap(BTN_LEFT, None),
                Input::Move(x, y) => {
                    self.emit(&[(EV_REL, REL_X, step(x, 500.0)), (EV_REL, REL_Y, step(y, 500.0))]);
                }
                Input::Scroll(dy) if dy.is_finite() => {
                    self.wheel -= dy.clamp(-2000.0, 2000.0) / 60.0;
                    let steps = self.wheel.trunc();
                    self.wheel -= steps;
                    if steps != 0.0 {
                        self.emit(&[(EV_REL, REL_WHEEL, steps as i32)]);
                    }
                }
                Input::Text(text) => {
                    for c in text.chars() {
                        let Some((key, modifier)) = keys(c, self.layout) else { continue };
                        self.tap(key, modifier);
                        // En español son teclas muertas: no se escriben hasta pulsar espacio
                        if matches!(c, '^' | '`') && self.layout != Layout::Us {
                            self.tap(57, None);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod device {
    use super::{Input, step};
    use enigo::{Axis, Button, Coordinate, Direction::{Click, Press, Release}, Enigo, InputResult, Key, Keyboard, Mouse, Settings};

    pub struct Device {
        enigo: Enigo,
        wheel: f64,
    }

    impl Device {
        /// macOS pide aquí el permiso de Accesibilidad.
        pub fn open() -> Result<Self, String> {
            let enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
            Ok(Self { enigo, wheel: 0.0 })
        }

        fn combo(&mut self, modifier: Key, key: Key) -> InputResult<()> {
            self.enigo.key(modifier, Press)?;
            let result = self.enigo.key(key, Click);
            self.enigo.key(modifier, Release)?;
            result
        }

        pub fn send(&mut self, input: Input) {
            let key = match &input {
                Input::Up => Some(Key::UpArrow),
                Input::Down => Some(Key::DownArrow),
                Input::Left => Some(Key::LeftArrow),
                Input::Right => Some(Key::RightArrow),
                Input::Select => Some(Key::Return),
                Input::Back | Input::Escape => Some(Key::Escape),
                Input::Play => Some(Key::Space),
                Input::Backspace => Some(Key::Backspace),
                Input::VolumeUp => Some(Key::VolumeUp),
                Input::VolumeDown => Some(Key::VolumeDown),
                Input::Mute => Some(Key::VolumeMute),
                _ => None,
            };
            let result = match (key, input) {
                (Some(key), _) => self.enigo.key(key, Click),
                // En macOS, Comando y corchete; en Windows, Alt y flecha
                (_, Input::PageBack) if cfg!(target_os = "macos") => self.combo(Key::Meta, Key::Unicode('[')),
                (_, Input::PageBack) => self.combo(Key::Alt, Key::LeftArrow),
                (_, Input::CloseTab) if cfg!(target_os = "macos") => self.combo(Key::Meta, Key::Unicode('w')),
                (_, Input::CloseTab) => self.combo(Key::Control, Key::Unicode('w')),
                (_, Input::Click) => self.enigo.button(Button::Left, Click),
                (_, Input::Move(x, y)) => {
                    self.enigo.move_mouse(step(x, 500.0), step(y, 500.0), Coordinate::Rel)
                }
                (_, Input::Scroll(dy)) if dy.is_finite() => {
                    self.wheel += dy.clamp(-2000.0, 2000.0) / 60.0;
                    let steps = self.wheel.trunc();
                    self.wheel -= steps;
                    if steps == 0.0 { Ok(()) } else { self.enigo.scroll(steps as i32, Axis::Vertical) }
                }
                (_, Input::Text(text)) => self.enigo.text(&text),
                _ => Ok(()),
            };
            if let Err(e) = result {
                tracing::warn!("control de programas: {e}");
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{device::*, *};

    #[test]
    fn types_in_each_layout() {
        assert_eq!(keys('A', Layout::Us), Some((30, Some(42))));
        assert_eq!(keys('ú', Layout::Latam), Some((22, None)));
        assert_eq!(keys('7', Layout::Us), Some((8, None)));
        assert_eq!(keys('@', Layout::Latam), Some((16, Some(100))));
        assert_eq!(keys('@', Layout::Us), Some((3, Some(42))));
        assert_eq!(keys('漢', Layout::Us), None);
        // Una contraseña no puede perder caracteres por el camino
        for layout in [Layout::Us, Layout::Spain, Layout::Latam] {
            for c in ' '..='~' {
                assert!(keys(c, layout).is_some(), "{c} en {layout:?}");
            }
        }
        assert_eq!(step(f64::NAN, 5.0), 0);
        assert_eq!(step(-99.0, 5.0), -5);
    }
}
