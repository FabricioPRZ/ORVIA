# Arquitectura

ORVIA es una app de Tauri 2: Rust maneja el equipo y React dibuja la pantalla. El teléfono no tiene
app propia: usa una página que sirve la misma TV.

```mermaid
flowchart LR
  T[Teléfono] -- HTTP y WebSocket :8787 --> A[orvia-api]
  A --> D[apps/desktop: estado de la TV]
  D --> UI[Pantalla en React]
  D --> S[orvia-system]
  D --> DB[(orvia-database: SQLite)]
  S -- ventanas X11, MPRIS y uinput --> B[Brave]
  S -- uinput o enigo --> P[Programas]
  S -- nmcli --> W[Wi-Fi]
```

## Carpetas

| Carpeta | Contenido |
|---|---|
| `apps/desktop/src` | Pantalla de la TV |
| `apps/desktop/src-tauri` | Programa principal: une todo lo demás. `tv.rs` guarda el estado y `remote.rs` arranca el control |
| `apps/desktop/scripts` | Genera la extensión de anuncios |
| `crates/orvia-core` | Datos comunes: inicio, widgets, catálogo y su validación |
| `crates/orvia-api` | Servidor local, página del teléfono, fondos y fotos |
| `crates/orvia-system` | Navegador, programas, ratón y teclado, y Wi-Fi |
| `crates/orvia-database` | Ajustes en SQLite, con migraciones y copia de seguridad |

## Cómo funciona

**Apps web.** El motor web de Tauri en Linux no reproduce contenido protegido, así que se abren en un
navegador a pantalla completa con perfil propio. `Session::open_plain` lo abre tal cual, sin DevTools ni
extensiones: Google rechaza los navegadores controlados y muchas páginas no reproducen si lo notan. El teléfono
lo maneja con ratón y teclado virtuales.

**Brave residente.** En X11, `resident.rs` deja Brave abierto sin ventanas (`--keep-alive-for-test`) y le pasa cada
página con `--new-window`. `windows.rs` encuentra sus ventanas por el perfil, que va en `WM_CLASS`, y las cierra,
minimiza o pone a pantalla completa. En Wayland, cada app abre y cierra su propio navegador.

**Modo de reserva.** Sin permiso para el ratón virtual, o con la música en Wayland y macOS, se usa
`Session::open`, que maneja la página con DevTools, solo en el propio equipo. Dibuja el cursor con
`Overlay.highlightQuad` (`Page::cursor` compensa el zoom y la escala), recupera las páginas trabadas y carga la
extensión de anuncios. Para entrar con Google cambia un momento a `open_plain`.

**Windows.** `desk.rs` encuentra el Brave de cada perfil por su ventana invisible `Chrome_MessageWindow`, lo cierra con
`WM_CLOSE` esperando a que termine y maneja la música con el reproductor del sistema (SMTC). `update.rs` descarga el
mismo tipo de instalador con el que se instaló, comprueba su SHA-256, lo abre y cierra ORVIA.

**Cerrar.** En Linux, `SIGTERM` va solo al proceso principal: si lo reciben también sus hijos, se pierden las cookies recientes.

**Programas.** Reciben ratón y teclado virtuales: `uinput` en Linux y `enigo` en Windows y macOS.

**Música.** Usa otro perfil del navegador, que se minimiza al volver al inicio. `player.rs` lee
lo que suena y maneja la pausa por MPRIS, el reproductor del escritorio.

**Rendimiento.** El cristal no usa `backdrop-filter`: `useAdaptiveGlass` desenfoca la foto una vez y
cada panel muestra su trozo. En Linux con X11 y más de 1,5 GB libres, al cerrar una app web su navegador
se queda abierto y sin ventanas para la siguiente; el primero se prepara 8 segundos después de arrancar. Si
quedan menos de 600 MB libres, se cierra.

**Anuncios.** `scripts/adblock.mjs` convierte las listas de AdGuard en una extensión que se copia al
perfil. Solo se usa en el modo de reserva, que además cierra las ventanas de otros sitios. En los demás casos
bloquean los escudos de Brave.

**Perfiles y escenas.** Cada perfil guarda su inicio, sus recientes y su fondo; el primero usa las claves de siempre.
Una escena se pone encima del inicio sin cambiarlo: la TV y el teléfono dibujan la escena activa, si hay una.

**Noticias y deportes.** `feeds.rs` pide titulares al RSS de búsqueda de Google Noticias, cada 25 minutos, y resultados
al marcador público de ESPN, cada 30 minutos o cada 2 si un equipo está jugando. El marcador no está documentado: si
cambia, el widget avisa y lo demás sigue igual. Google ofrece su RSS solo para uso personal y no comercial.

**Red.** Un hilo consulta `nmcli` cada 3 segundos. Si no hay conexión enciende el Wi-Fi y, si hace
falta, crea la red propia. Al cambiar la dirección de la TV, el control se reinicia en la nueva.

**Cambios.** Cuando algo cambia, la TV y los teléfonos reciben un aviso y vuelven a leer el estado.

## API local

En `http://<dirección de la TV>:8787`:

| Ruta | Método | Uso |
|---|---|---|
| `/` | GET | Página del teléfono |
| `/ws` | WebSocket | Órdenes del control y avisos de cambio |
| `/api/state` | GET | Estado completo |
| `/api/home` | PUT | Guarda apps, widgets, ciudad, nota y cuenta atrás |
| `/api/launch` | POST | Abre una app: `{"id"}`. Con `url:` delante, una dirección. `name` es el nombre en «Seguir viendo» |
| `/api/recents` | DELETE | Borra «Seguir viendo» |
| `/api/profiles` | POST | Crea, elige, renombra o borra un perfil |
| `/api/scene` | POST | Pone una escena o la quita |
| `/api/countdown` | POST | Prueba la cuenta regresiva en la TV |
| `/show`, `/api/show`, `/api/show/keep` | POST, DELETE, POST | Envía una foto en JPEG, termina, o guarda las enviadas |
| `/api/leagues`, `/api/teams?league=` | GET | Ligas y equipos del widget Deportes |
| `/api/media` | POST, DELETE | Controla la música: `{"action"}`; o la cierra |
| `/api/wallpaper` | POST | Elige un fondo incluido: `{"id"}` |
| `/api/sign-in` | POST | Entra en el modo para iniciar sesión o sale de él: `{"on"}` |
| `/api/ambient` | POST | Muestra el modo ambiente |
| `/api/programs` | GET | Programas instalados |
| `/api/install` | POST | Instala un programa del catálogo: `{"id"}` |
| `/api/networks` | GET, POST | Lista las redes; o cambia: `{"ssid", "password"}` |
| `/wallpaper` | GET, POST | Fondo actual; o uno nuevo en JPEG |
| `/wallpapers`, `/wallpapers/{id}` | GET | Fondos incluidos |
| `/photos`, `/photos/{id}` | GET, POST, DELETE | Fotos del widget, en JPEG |

Las fotos enviadas a la TV quedan solo en memoria, hasta 40. Las imágenes pueden pesar hasta 8 MB. Las órdenes de `/ws` son los valores de `Input`, en
`crates/orvia-system/src/browser.rs`.

## Seguridad y privacidad

El control está abierto a propósito: **cualquiera en la red local puede usar la TV**. A cambio, se
limita lo que se puede pedir:

- El servidor escucha solo en la dirección local de la TV y rechaza peticiones hechas desde otras
  páginas web.
- El teléfono envía identificadores, nunca rutas ni comandos. Solo se instalan programas del catálogo.
- Las páginas ancladas deben empezar por `http://` o `https://`, y todo se valida antes de guardar.
- La red local va sin cifrar (HTTP): la contraseña del Wi-Fi que envía el teléfono podría leerla
  alguien conectado a esa red. ORVIA no la guarda ni la registra; la conserva NetworkManager.
- No hay telemetría. ORVIA consulta Open-Meteo para el clima, con la ciudad elegida; Google Noticias, con tus temas; y
  ESPN, con las ligas de tus equipos. El navegador se
  conecta a las páginas que abras y a sus propios servicios.
