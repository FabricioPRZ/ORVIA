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
  S -- DevTools --> B[Brave]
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
navegador a pantalla completa con perfil propio. ORVIA lo maneja con el protocolo DevTools, que solo
escucha en el propio equipo. El cursor lo dibuja el navegador, no la página, para que se vea sobre
cualquier video. Si una página se cae o se traba, se recupera sola.

**Puntero.** El ratón se envía en la unidad de la página y la flecha se dibuja con `Overlay.highlightQuad`,
que ignora el zoom y aplica dos veces la escala de la pantalla. `Page::cursor` lo compensa.

**Inicio de sesión.** Google rechaza los navegadores con DevTools abierto. `Session::open_plain` abre el
mismo perfil sin él y se maneja con ratón y teclado virtuales; al terminar se vuelve a abrir como siempre. Al cerrar,
`SIGTERM` va solo al proceso principal: si lo reciben también sus hijos, se pierden las cookies recientes.

**Páginas ancladas y enlaces.** Lo que no es del catálogo también usa `open_plain`: sin DevTools ni la extensión, y
con los escudos de Brave. Como comparte perfil, antes se cierra el navegador aparcado y luego se prepara otro.

**Programas.** Reciben ratón y teclado virtuales: `uinput` en Linux y `enigo` en Windows y macOS.

**Música.** Usa otro perfil del navegador, que se minimiza al volver al inicio. Un script lee lo que
suena con la API Media Session y maneja la pausa.

**Rendimiento.** El cristal no usa `backdrop-filter`: `useAdaptiveGlass` desenfoca la foto una vez y
cada panel muestra su trozo. En Linux con X11 y más de 1,5 GB libres, al cerrar una app web su navegador
se queda minimizado y vacío para la siguiente; el primero se prepara 8 segundos después de arrancar. Si
quedan menos de 600 MB libres, se cierra.

**Anuncios.** `scripts/adblock.mjs` convierte las listas de AdGuard en una extensión que se copia al
perfil. Además, ORVIA cierra las ventanas que abre una página si son de otro sitio.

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
| `/api/launch` | POST | Abre una app: `{"id"}`. Con `url:` delante, una dirección |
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

Las imágenes pueden pesar hasta 8 MB. Las órdenes de `/ws` son los valores de `Input`, en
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
- No hay telemetría. ORVIA consulta Open-Meteo para el clima, con la ciudad elegida. El navegador se
  conecta a las páginas que abras y a sus propios servicios.
