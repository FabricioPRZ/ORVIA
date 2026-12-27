# Desarrollo

## Preparar el equipo

- [Rust](https://rustup.rs) estable, 1.97 o posterior.
- [Node](https://nodejs.org) 22 o posterior.
- Las [dependencias de Tauri](https://tauri.app/start/prerequisites/) de tu sistema. En Ubuntu y Debian:

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev patchelf xdg-utils
```

- Brave, para abrir las apps web.

## Ejecutar

```sh
cd apps/desktop
npm install
npm run tauri dev
```

Repite `npm install` después de un `git pull` que cambie `package-lock.json`. La primera vez tarda:
las listas de anuncios ocupan unos 365 MB en `node_modules`, aunque ORVIA solo incluye 11 MB.

Cierra antes la ORVIA instalada: ambas usan el puerto 8787 y los mismos datos.

| Comando, desde `apps/desktop` | Qué hace |
|---|---|
| `npm run tauri dev` | Abre ORVIA y recarga la interfaz al guardar |
| `npm run build` | Comprueba los tipos y compila la interfaz |
| `npm run adblock` | Regenera la extensión de anuncios; `dev` y `build` ya lo hacen |
| `npx tauri build` | Crea los instaladores de tu sistema en `target/release/bundle` |

La página del teléfono está en `crates/orvia-api/src/page` y va dentro del programa: `tauri dev`
recompila al cambiarla.

## Probar

`npm run build` va primero, porque las pruebas necesitan la interfaz y la extensión generadas:

```sh
(cd apps/desktop && npm run build)
cargo test --workspace --locked
```

Hay una prueba más, que maneja un navegador de verdad:

```sh
ORVIA_TEST_BROWSER=/usr/bin/brave-browser cargo test -p orvia-system -- --include-ignored
```

GitHub ejecuta las pruebas y crea los instaladores de los tres sistemas en cada pull request.

## Publicar una versión

1. Sube `version` en `apps/desktop/src-tauri/tauri.conf.json`.
2. Añade la versión a [`CHANGELOG.md`](../CHANGELOG.md).
3. Fusiona en `main`.

GitHub compila, crea el lanzamiento y apt lo ofrece como actualización; tarda unos 15 minutos. Si la
versión no cambia, no se publica nada.

## Cambios habituales

- **Añadir una app al catálogo:** edita `crates/orvia-core/src/catalog.json`.
- **Cambiar la base de datos:** añade una migración al final de `MIGRATIONS`, en
  `crates/orvia-database/src/lib.rs`. Una ya publicada no se edita.
- **Actualizar las listas de anuncios:** `npm install -D -E @adguard/dnr-rulesets@latest`.
- **Diseño:** cristal transparente que se adapta al fondo, sin morados en la interfaz.
