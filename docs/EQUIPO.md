# Dedicar un equipo a la TV

Guía para dejar una laptop, una mini PC o una torre conectada siempre al televisor: si sirve, qué
sistema ponerle, qué cables comprar y cómo dejarla lista.

1. [Mira qué componentes tiene](#1-mira-qué-componentes-tiene)
2. [Comprueba si alcanza](#2-comprueba-si-alcanza)
3. [Elige el sistema](#3-elige-el-sistema)
4. [Conecta la imagen](#4-conecta-la-imagen)
5. [Conecta el sonido](#5-conecta-el-sonido)
6. [Instala y deja todo automático](#6-instala-y-deja-todo-automático)
7. [Ejemplo: una Toshiba de 2011](#ejemplo-una-toshiba-de-2011)
8. [Si algo falla](#si-algo-falla)

> [!NOTE]
> ORVIA no tiene requisitos medidos en muchos equipos. Las recomendaciones de los pasos 2 y 3 son
> orientativas; los requisitos oficiales llevan enlace.

## 1. Mira qué componentes tiene

| Sistema | Dónde |
|---|---|
| Windows | `Ctrl + Mayús + Esc` › Rendimiento: procesador, memoria, disco (HDD o SSD) y gráficos |
| macOS | Menú Apple › Acerca de esta Mac |
| Linux | El comando de abajo |

```sh
lscpu | grep -E 'Architecture|Arquitectura|Model name|Nombre del modelo'
free -h
lsblk -d -o NAME,ROTA,SIZE,MODEL   # ROTA 1 = disco mecánico, 0 = SSD
lspci | grep -iE 'vga|3d|network'
[ -d /sys/firmware/efi ] && echo UEFI || echo BIOS
```

Fíjate también en los conectores: HDMI, DisplayPort, USB-C, VGA o DVI, y la salida de audífonos.

## 2. Comprueba si alcanza

| Componente | Justo | Recomendado |
|---|---|---|
| Procesador | 2 núcleos de 64 bits, desde 2011 | 4 núcleos, desde 2017 |
| Memoria | 4 GB | 8 GB |
| Disco | Mecánico, 20 GB libres | SSD de 120 GB o más |
| Gráficos | Integrados, para 720p o 1080p | Los que decodifican VP9 o AV1 |
| Red | Wi-Fi de 5 GHz o cable | Cable de red |

**No sirven** los equipos de 32 bits, las Raspberry Pi ni otros Linux con procesador ARM: ORVIA no
tiene paquete para ellos.

**Qué mejorar primero:** cambia el disco mecánico por un SSD; es lo que más acorta el encendido y la
apertura de apps. Después, sube la memoria a 8 GB. Con más de 1,5 GB libres, ORVIA además
deja Brave preparado para abrir las apps antes (en Linux con X11).

### El video depende de los gráficos

Si los gráficos no decodifican el formato del video, lo hace el procesador: se calienta y puede ir a
tirones. En los integrados de Intel
([tabla oficial del controlador](https://chromium.googlesource.com/chromiumos/third_party/libva-intel-media-driver/+/refs/heads/firmware-R126-15885.B/README.md)):

| Intel Core | H.264 | VP9 | AV1 | Qué esperar |
|---|---|---|---|---|
| 5.ª generación y anteriores | Sí | No | No | 720p o 1080p |
| 6.ª | Sí | Parcial | No | 1080p |
| 7.ª a 10.ª | Sí | Sí | No | 1080p, y 4K en algunos servicios |
| 11.ª y posteriores | Sí | Sí | Sí | 4K |

La generación está en el nombre: i5-**2**450M es de 2.ª e i5-**11**35G7, de 11.ª.

- **En Linux** el navegador no garantiza usar esa ayuda
  ([Chromium no le da soporte oficial](https://chromium.googlesource.com/chromium/src.git/+show/lkgr/docs/gpu/vaapi.md)).
  En un equipo antiguo, si un video va a tirones, baja su calidad a 720p.
- **Netflix** llega a 1080p en Linux y a 4K en Windows solo con Edge o Chrome y un equipo compatible.
  Brave [no está en su lista](https://help.netflix.com/en/node/30081), así que puede dar menos calidad.

## 3. Elige el sistema

**Para una TV dedicada recomendamos Linux:** es donde ORVIA hace más cosas. Entra sola sin contraseña,
cambia el Wi-Fi desde el teléfono, crea su propia red y se actualiza desde Ajustes.

```mermaid
flowchart TD
  A{¿Es una Mac?} -- Sí --> M{¿Admite macOS 13 o posterior?}
  M -- Sí --> MAC[Déjale macOS]
  M -- "No, y es Intel" --> L
  A -- No --> B{¿Procesador de 64 bits?}
  B -- No --> X[No es compatible]
  B -- Sí --> C{¿Necesitas Windows o Netflix en 4K?}
  C -- "Sí, y cumple los requisitos" --> W[Windows 11]
  C -- No --> L{¿Cuánta memoria tiene?}
  L -- 2 a 4 GB --> D[Debian 13 con XFCE]
  L -- 4 a 8 GB --> E[Linux Mint XFCE o Debian 13 con XFCE]
  L -- Más de 8 GB --> F[Linux Mint Cinnamon, Ubuntu o Debian]
```

| Tu equipo | Sistema | Por qué |
|---|---|---|
| Antiguo (2011–2016), 2 a 4 GB o disco mecánico | **[Debian 13](https://www.debian.org/distrib/) con XFCE** | El más ligero de la lista. Con 2 GB funciona muy justo: una sola app a la vez |
| Antiguo o medio, 4 a 8 GB | **[Linux Mint](https://linuxmint.com/download.php) XFCE** | Igual de ligero y más fácil de instalar |
| 2017 o posterior, 8 GB o más | **Linux Mint Cinnamon, Ubuntu o Debian** | Cualquiera va sobrado |
| Gráficos o Wi-Fi muy recientes | **Ubuntu**, la versión más nueva | Suele reconocer antes el equipo nuevo |
| Cumple los requisitos y quieres Netflix en 4K | **Windows 11**, con Edge | Para 4K tendrás que abrir Netflix en Edge, fuera de ORVIA |
| Mac con macOS 13 o posterior | **macOS** | No hace falta cambiarlo |

Requisitos oficiales:

| Sistema | Memoria | Disco | Otros |
|---|---|---|---|
| [Debian 13 con escritorio](https://www.debian.org/releases/stable/amd64/ch03s04.en.html) | 1 GB; 2 GB recomendado | 10 GB | 64 bits |
| [Linux Mint 27](https://linuxiac.com/linux-mint-27-officially-released-with-full-wayland-support/) | 2 GB | 20 GB | 64 bits; con actualizaciones hasta 2031 |
| [Windows 11](https://www.microsoft.com/windows/windows-11-specifications) | 4 GB | 64 GB | UEFI, arranque seguro, TPM 2.0 y procesador compatible |
| [Brave](https://support.brave.app/hc/en-us/articles/360021357112-What-are-the-system-requirements-to-install-Brave) | — | — | Windows 10, macOS 13, Debian 10, Ubuntu 18.04 o Mint 19, o posteriores |

- **Windows 10:** no lo instales de nuevo. Los hogares inscritos reciben parches solo
  [hasta el 12 de octubre de 2027](https://bleepingcomputer.com/news/microsoft/microsoft-quietly-extends-free-windows-10-esu-support-to-october-2027).
- **Fedora y otros Linux:** ORVIA funciona, pero `orvia-tv` y la actualización desde Ajustes son para
  Debian, Ubuntu y Mint.
- **X11 o Wayland:** si al entrar puedes elegir, usa X11 («Xorg»). Ahí las apps web abren antes.

## 4. Conecta la imagen

Usa la primera fila que coincida con tu equipo. La TV se supone con HDMI.

| Salida del equipo | Qué comprar | ¿Lleva sonido? |
|---|---|---|
| **HDMI** | Cable HDMI | Sí |
| **Mini o micro HDMI** | Cable de mini o micro HDMI a HDMI | Sí |
| **USB-C** con video | Cable o adaptador de USB-C a HDMI | Sí |
| **DisplayPort o Mini DisplayPort** | Cable o adaptador de DisplayPort a HDMI | Casi siempre |
| **DVI** | Cable de DVI a HDMI, más [cable de audio](#5-conecta-el-sonido) | Normalmente no |
| **VGA** | Convertidor **activo** de VGA a HDMI, con USB para corriente y entrada de audio | Solo con su cable de audio |

Antes de comprar:

- **USB-C:** no todos sacan video. Busca en el manual «DisplayPort Alt Mode», USB4 o Thunderbolt.
- **Los adaptadores van en un solo sentido.** Pide «de DisplayPort **a** HDMI», no al revés. Si tu
  DisplayPort no lleva el símbolo DP++,
  [elige uno activo](https://www.dell.com/support/kbdoc/en-uk/000125170/hdmi-to-displayport-dp-conversion-information).
- **VGA:** un cable de VGA a HDMI sin electrónica no funciona. Además, algunos servicios pueden negarse
  a reproducir o bajar la calidad, porque VGA no protege la señal.
- **TV antigua sin HDMI:** si tiene VGA («PC IN»), úsala con un cable VGA y otro de audio. Si solo tiene
  los conectores rojo, blanco y amarillo, necesitas un convertidor de HDMI a AV; el texto se verá borroso.

### Qué cable HDMI

Según [HDMI.org](https://hdmi.org/resource/cables):

| Quieres | Cable |
|---|---|
| 1080p, o 4K a 30 Hz | High Speed |
| 4K a 60 Hz | Premium High Speed |
| 4K a 120 Hz u 8K | Ultra High Speed |

Para una laptop antigua basta un High Speed; uno más caro no mejora la imagen. Compra solo el largo que
necesites: con más de 5 metros aumentan los cortes.

### Ajustar la imagen

1. Apaga ambos, conecta el cable, enciende la TV y elige esa entrada (HDMI 1, HDMI 2…). Luego enciende
   el equipo.
2. Deja **solo la TV** como pantalla, para que ORVIA no se abra en la de la laptop:
   - **XFCE:** Configuración › Pantalla. Apaga la pantalla interna y marca la TV como principal.
   - **GNOME y Cinnamon:** Configuración › Pantallas.
   - **Windows:** `Windows + P` › Solo segunda pantalla.
   - **macOS:** Configuración del Sistema › Pantallas.
3. Elige 1920x1080 a 60 Hz. En un equipo antiguo hazlo también si la TV es 4K: irá más fluido.
4. Si la TV corta los bordes, busca en su menú de imagen «Ajuste a pantalla», «Just Scan» o «1:1».
   Activa también el modo Juego o PC para que el cursor responda antes.

## 5. Conecta el sonido

| Dónde quieres oírlo | Cable |
|---|---|
| **En la TV, con HDMI, USB-C o DisplayPort** | Ninguno más: va en el mismo |
| **En la TV, con VGA o DVI** | De 3,5 mm a 3,5 mm, desde la salida de audífonos hasta la entrada de audio de la TV o del convertidor. Si la TV la tiene roja y blanca, de 3,5 mm a 2 RCA |
| **Barra de sonido o teatro en casa** | HDMI desde la TV, en los puertos marcados ARC o eARC de ambos; o cable óptico |
| **Bocinas de computadora** | 3,5 mm, directo al equipo o a la salida de audífonos de la TV |
| **Bluetooth** | Ninguno, pero la voz puede ir desfasada de la imagen |

Aunque el cable lleve sonido, el equipo puede seguir usando sus bocinas. Elige la TV como salida:

- **XFCE:** instala `sudo apt install pavucontrol`, ábrelo («Control de volumen de PulseAudio») y, en
  **Configuración**, elige el perfil **HDMI** o **DisplayPort**. En **Dispositivos de salida**, márcalo
  como predeterminado.
- **GNOME y Cinnamon:** Configuración › Sonido › Salida.
- **Windows:** clic en el icono de volumen y elige la TV.
- **macOS:** Configuración del Sistema › Sonido › Salida.

Para probarlo, reproduce un video y sube el volumen tanto en la TV como en el equipo. El teléfono
controla el volumen del equipo; una buena base es dejar la TV a la mitad.

## 6. Instala y deja todo automático

> [!CAUTION]
> Instalar un sistema borra el disco. Copia antes tus fotos y archivos a otro lugar.

### Linux

1. Desde otra computadora, descarga la imagen de Debian, Mint o Ubuntu y grábala en una memoria USB de
   8 GB con [balenaEtcher](https://etcher.balena.io) o [Rufus](https://rufus.ie). La memoria se borra.
2. Enciende el equipo con la memoria puesta y abre el menú de arranque. Suele ser `F12`, `F2`, `F9` o
   `Esc`, según la marca.
3. Instala. En Debian:
   - Deja **vacía la contraseña de root**, para que tu usuario pueda usar `sudo`.
   - En la selección de programas, marca solo **XFCE** y las utilidades estándar.
4. Conecta la TV y ajusta la imagen y el sonido, como arriba.
5. Instala ORVIA y Brave:

   ```sh
   sudo apt install -y curl
   curl -fsSL https://raw.githubusercontent.com/FabricioPRZ/ORVIA/main/install.sh | sudo sh
   ```

6. Abre ORVIA y comprueba el control desde el teléfono. Después, déjalo automático:

   ```sh
   sudo orvia-tv on
   sudo reboot
   ```

   Lee antes [qué cambia y cómo deshacerlo](INSTALAR.md#usar-el-equipo-solo-como-tv): el equipo queda
   sin contraseña. Si tras reiniciar la pantalla queda en negro, pulsa `Ctrl + Alt + F3`, entra con tu
   usuario y ejecuta `sudo orvia-tv off` y `sudo reboot`.

### Windows

`orvia-tv` es solo para Linux; aquí se hace a mano:

1. Instala el `.exe` de la [última versión](https://github.com/FabricioPRZ/ORVIA/releases/latest).
2. **Abrir al encender:** pulsa `Windows + R`, escribe `shell:startup` y copia ahí el acceso directo de ORVIA.
3. **Sin contraseña:** usa [Autologon](https://learn.microsoft.com/en-us/sysinternals/downloads/autologon),
   de Microsoft.
4. **Que no se duerma:** Configuración › Sistema › Energía. Pon «Nunca» en pantalla y suspensión.

### macOS

1. Instala el `.dmg` y [Brave](https://brave.com/download/).
2. **Abrir al encender:** Configuración del Sistema › General › Ítems de inicio. Añade ORVIA.
3. **Sin contraseña:** Configuración del Sistema › Usuarios y grupos ›
   [Iniciar sesión automáticamente](https://support.apple.com/es-lamr/HT201476). No está disponible con
   FileVault activado.
4. **Que no se duerma:** Configuración del Sistema › Pantalla de bloqueo y Batería o Energía.

### Si es una laptop

- **Tapa:** déjala abierta hasta configurarla. En XFCE, Configuración › Gestor de energía › «Al cerrar la
  tapa»: elige que no haga nada. En Windows, Panel de control › Opciones de energía.
- **Calor:** no tapes las rejillas ni la metas en un mueble cerrado. Si es vieja, límpiale el ventilador.
- **Batería:** déjala siempre conectada a la corriente. Si la batería está hinchada, deja de usarla y
  retírala.

### Colocación y encendido

- Acércala al router o usa cable de red: evita la mayoría de los cortes de video.
- El control de la TV no maneja el equipo: casi ninguna computadora admite HDMI-CEC. Se usa el teléfono.
- El teléfono no puede encender el equipo. En muchas mini PC y torres, la BIOS tiene «Restore on AC
  Power Loss», que lo enciende al recibir corriente.

## Ejemplo: una Toshiba de 2011

Es el equipo para el que se está afinando ORVIA:

| Componente | Tiene | Qué significa |
|---|---|---|
| Procesador y gráficos | Intel Core de 2.ª generación, integrados | Sin VP9 ni AV1: mejor 720p, o 1080p si va fluido |
| Memoria | 6 GB | Suficiente con un escritorio ligero |
| Disco | Mecánico, 298 GB | Es el freno principal; un SSD es la mejor mejora |
| Sistema | Debian 13 con XFCE, en X11 | El recomendado para ella |
| Salida de video | VGA | No lleva sonido: hace falta un cable de audio aparte |

Qué comprar para ella, según la TV:

- **Si la TV tiene entrada VGA («PC IN»):** un cable VGA macho a macho y uno de audio de 3,5 mm a 3,5 mm.
  Es lo más barato y no necesita convertidor.
- **Si la TV solo tiene HDMI:** un convertidor activo **de VGA a HDMI** con entrada de audio y corriente
  por USB, un cable de audio de 3,5 mm a 3,5 mm (muchos convertidores lo incluyen) y un cable High Speed HDMI.

En los dos casos el audio sale por la conexión de audífonos de la laptop, así que en
[la salida de sonido](#5-conecta-el-sonido) hay que elegir los audífonos o el audio analógico, no HDMI.

## Si algo falla

| Problema | Qué hacer |
|---|---|
| La TV dice «Sin señal» | Comprueba la entrada elegida, prueba otro puerto y otro cable, y reinicia el equipo con la TV encendida |
| ORVIA sale en la laptop y no en la TV | Deja solo la TV como pantalla y vuelve a abrir ORVIA |
| Se ve pero no se oye | Elige la TV como [salida de sonido](#5-conecta-el-sonido). Con VGA o DVI hace falta el cable de audio |
| La imagen parpadea o se corta | Cambia el cable por uno más corto o baja a 1080p a 60 Hz |
| Los bordes quedan fuera | Activa «Ajuste a pantalla» o «Just Scan» en la TV |
| El video va a tirones | Baja la calidad a 720p, cierra otros programas y comprueba el Wi-Fi |
| Netflix se ve con poca calidad | Es un límite del navegador o del adaptador: mira [el video](#el-video-depende-de-los-gráficos) |
| El teléfono no conecta | Mira [Usar ORVIA](USO.md#si-algo-falla) |
