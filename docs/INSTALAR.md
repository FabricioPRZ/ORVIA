# Instalar ORVIA

## Ubuntu, Debian, Mint y derivados

```sh
curl -fsSL https://raw.githubusercontent.com/FabricioPRZ/ORVIA/main/install.sh | sudo sh
```

El comando añade ORVIA a apt, la instala y, si no encuentra Brave (de apt, Snap o Flatpak), lo
instala también. Solo hay paquetes para equipos de 64 bits (amd64).

| Para | Comando |
|---|---|
| Actualizar | En la TV, Ajustes › Buscar actualizaciones, o `sudo apt update && sudo apt upgrade` |
| Instalar sin Brave | `curl -fsSL https://raw.githubusercontent.com/FabricioPRZ/ORVIA/main/install.sh \| sudo ORVIA_SKIP_BRAVE=1 sh` |
| Desinstalar | `sudo apt remove orvia && sudo rm /etc/apt/sources.list.d/orvia.list` |

Los paquetes llegan por HTTPS desde los lanzamientos de GitHub y no llevan firma GPG propia. Tus
datos se conservan al desinstalar; están en la carpeta que indica [Tus datos](#tus-datos).

## Usar el equipo solo como TV

¿Aún eliges equipo, sistema o cables? Empieza por [Dedicar un equipo a la TV](EQUIPO.md).

En Debian, Ubuntu y derivados con GNOME, KDE, XFCE u otro escritorio que use GDM, SDDM o LightDM:

```sh
sudo orvia-tv on
sudo reboot
```

Si `sudo` no funciona, entra antes como administrador con `su -` y ejecuta `orvia-tv on USUARIO`.

Desde entonces, el equipo:

- arranca sin mostrar el menú de GRUB; si algún día lo necesitas, pulsa `Esc` justo al encender;
- entra solo en tu usuario y abre ORVIA a pantalla completa;
- no se bloquea ni se suspende;
- no pide contraseña para instalar, actualizar ni administrar nada.

Tu contraseña sigue existiendo. Para volver a como estaba: `sudo orvia-tv off`. Si lo activaste antes de
la versión 0.6.0, ejecuta otra vez `sudo orvia-tv on` para ocultar el menú de GRUB.

> [!WARNING]
> Quien toque el equipo, o cualquier programa que se abra en él, tendrá control total. El control del
> teléfono tampoco pide contraseña, así que lo mismo vale para quien esté en tu red. Úsalo solo en un
> equipo dedicado a la TV y sin datos importantes.

La primera vez tendrás que volver a iniciar sesión en Netflix, Spotify y las demás: Brave deja de
guardar las sesiones en el llavero, que pediría la contraseña al arrancar. Por lo mismo, en este modo
quedan menos protegidas en el disco.

## Otros sistemas

Descarga el archivo de la [última versión](https://github.com/FabricioPRZ/ORVIA/releases/latest):

| Sistema | Archivo | Cómo se instala |
|---|---|---|
| Fedora | `.rpm` | `sudo dnf install ./ORVIA-*.rpm` |
| Otro Linux | `.AppImage` | Dale permiso de ejecución y ábrelo |
| Windows 10 y 11 | `.exe` (recomendado) o `.msi` | No está firmado: en el aviso de SmartScreen, «Más información › Ejecutar de todas formas» |
| macOS | `.dmg` | No está firmado por Apple: la primera vez, Ajustes › Privacidad y seguridad › Abrir igualmente |

**Actualizar:** en Windows, Ajustes › Buscar actualizaciones lo hace todo. Con el `.exe` no pide nada; con el
`.msi`, Windows pide confirmar cada vez. En macOS, Fedora y con el AppImage solo abre la descarga: instala el
archivo nuevo encima.

**Brave:** el `.exe` de Windows lo instala con `winget` si falta. Con el `.msi`, en macOS, en Fedora
y con el AppImage hay que instalarlo a mano desde [brave.com](https://brave.com/download/).

## Requisitos

- **Red:** el teléfono y la TV deben estar en la misma red. Si hay cortafuegos, abre el puerto TCP
  8787; en Ubuntu, `sudo ufw allow 8787/tcp`.
- **Navegador:** Brave. Si no está, ORVIA usa Chrome, Edge, Chromium o Firefox, en ese orden. Chromium
  no reproduce Netflix ni similares, y con Firefox no hay cursor dibujado ni bloqueador propio.
- **Manejar programas en Linux:** el `.deb` y el `.rpm` dan el permiso necesario. Con el AppImage hay
  que copiar [`60-orvia.rules`](../apps/desktop/src-tauri/linux/60-orvia.rules) a
  `/etc/udev/rules.d/` y reiniciar.
- **Manejar programas en macOS:** da permiso a ORVIA en Ajustes › Privacidad y seguridad ›
  Accesibilidad.
- **Wi-Fi desde el teléfono:** solo en Linux, con NetworkManager.
- **Red propia:** la tarjeta Wi-Fi debe admitir modo AP; se comprueba con
  `nmcli -f WIFI-PROPERTIES.AP device show`. En Debian y Ubuntu hace falta `dnsmasq-base`.
- **Instalar programas desde el teléfono:** solo en Linux, con Flatpak.

## Tus datos

| Sistema | Datos | Registros |
|---|---|---|
| Linux | `~/.local/share/com.orvia.desktop` | `logs`, dentro de la misma carpeta |
| Windows | `%APPDATA%\com.orvia.desktop` | `%LOCALAPPDATA%\com.orvia.desktop\logs` |
| macOS | `~/Library/Application Support/com.orvia.desktop` | `~/Library/Logs/com.orvia.desktop` |

Ahí están tus ajustes, fotos y los perfiles del navegador, con las sesiones que hayas iniciado. Si el
navegador es de Snap o Flatpak, su perfil está en la carpeta de ese navegador. Se guardan los
registros de los últimos 7 días.
