# Instalar ORVIA

## Linux (Ubuntu, Debian, Mint)

```sh
curl -fsSL https://raw.githubusercontent.com/FabricioPRZ/ORVIA/main/install.sh | sudo sh
```

Instala ORVIA y, si falta, Brave. Para actualizar, como cualquier otro programa:

```sh
sudo apt update && sudo apt upgrade
```

Los paquetes se descargan por HTTPS desde los lanzamientos de GitHub y no llevan firma GPG.

## Otros sistemas

Descarga el archivo de la [última versión](https://github.com/FabricioPRZ/ORVIA/releases/latest):

| Sistema | Archivo | Nota |
|---|---|---|
| Fedora | `.rpm` | `sudo dnf install ./ORVIA-*.rpm` |
| Otro Linux | `.AppImage` | Dar permiso de ejecución y abrir |
| Windows 10 y 11 | `.exe` o `.msi` | Sin firma: SmartScreen avisa; «Más información › Ejecutar de todas formas» |
| macOS | `.dmg` | Sin firma de Apple: la primera vez, Ajustes › Privacidad y seguridad › Abrir igualmente |

## Publicar una versión

Sube el número en `apps/desktop/src-tauri/tauri.conf.json` y fusiona en `main`: GitHub
compila, crea el lanzamiento y apt lo ofrece como actualización.

## Qué funciona en cada sistema

| | Linux | Windows | macOS |
|---|---|---|---|
| Pantalla, widgets, control y fondo desde el teléfono | Sí | Sí | Sí |
| Accesos web a pantalla completa | Sí | Sí | Sí |
| Abrir programas instalados | Sí | Sí | Sí |
| Manejar programas con el teléfono | Con el `.deb` o `.rpm` | Sí | Con permiso de Accesibilidad |
| Cerrar programas con «Cerrar» | Sí | No: vuelve a ORVIA | Sí |
| Música de fondo con portada y controles | Sí | Sí | Sí |
| Instalar programas desde el teléfono | Con Flatpak | No | No |
| Cambiar el Wi-Fi y red propia sin conexión | Con NetworkManager | No | No |

## Requisitos

- **Apps web:** se abren en Brave; si no está, en Chrome, Edge, Chromium o Firefox. ORVIA activa
  Widevine en su propio perfil de Brave para Netflix, Spotify y similares. Brave lo descarga
  la primera vez, así que puede hacer falta cerrar y volver a abrir la app.
- **Manejar programas en Linux:** usa `/dev/uinput`. El paquete instala una regla que da permiso
  a quien tiene la sesión abierta. Con el AppImage hay que copiar `linux/60-orvia.rules` a mano.
- **Música:** usa un perfil de Brave aparte; se inicia sesión una vez ahí.
- **Red propia:** la tarjeta Wi-Fi debe admitir modo AP. Se comprueba con
  `nmcli -f WIFI-PROPERTIES.AP device show`. En Debian y Ubuntu hace falta `dnsmasq-base`.
- El teléfono y la TV deben estar en la misma red. Si hay cortafuegos, abre el puerto TCP 8787.
