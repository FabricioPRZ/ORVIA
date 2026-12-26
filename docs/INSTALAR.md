# Instalar ORVIA

Los instaladores se generan solos en GitHub: pestaña **Actions › Instaladores**, última
ejecución, apartado **Artifacts**. Se descargan como `.zip`.

| Sistema | Archivo | Nota |
|---|---|---|
| Ubuntu, Debian, Mint | `.deb` | `sudo apt install ./ORVIA_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./ORVIA-*.rpm` |
| Otro Linux | `.AppImage` | Dar permiso de ejecución y abrir |
| Windows 10 y 11 | `.exe` o `.msi` | Sin firma: SmartScreen avisa; «Más información › Ejecutar de todas formas» |
| macOS | `.dmg` | Sin firma de Apple: la primera vez, Ajustes › Privacidad y seguridad › Abrir igualmente |

## Qué funciona en cada sistema

| | Linux | Windows | macOS |
|---|---|---|---|
| Pantalla, widgets, control y fondo desde el teléfono | Sí | Sí | Sí |
| Accesos web a pantalla completa | Sí | Sí | Sí |
| Abrir programas instalados | Sí | Sí | Sí |
| Cerrarlos con «Inicio» | Sí | No | No |
| Instalar programas desde el teléfono | Con Flatpak | No | No |
| Cambiar el Wi-Fi y red propia sin conexión | Con NetworkManager | No | No |

## Requisitos

- **Netflix, Disney+ y similares** necesitan Google Chrome, Edge o Brave: el motor web de
  Tauri en Linux no reproduce contenido con DRM. En Chromium no funcionan.
- **Red propia:** la tarjeta Wi-Fi debe admitir modo AP. Se comprueba con
  `nmcli -f WIFI-PROPERTIES.AP device show`. En Debian y Ubuntu hace falta `dnsmasq-base`.
- El teléfono y la TV deben estar en la misma red. Si hay cortafuegos, abre el puerto TCP 8787.
