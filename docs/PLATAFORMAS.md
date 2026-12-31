# Plataformas

## Qué funciona en cada sistema

| | Linux | Windows | macOS |
|---|---|---|---|
| Pantalla, widgets, control y fondos | Sí | Sí | Sí |
| Apps web a pantalla completa | Sí | Sí | Sí |
| Música de fondo con portada y controles | Sí | Sí | Sí |
| Abrir programas instalados | Sí | Sí | Sí |
| Manejar programas con el teléfono | Con el `.deb` o `.rpm` | Sí | Con permiso de Accesibilidad |
| Cerrar programas desde el teléfono | Sí | No: vuelve a ORVIA | Sí |
| Instalar programas desde el teléfono | Con Flatpak | No | No |
| Cambiar el Wi-Fi y crear una red propia | Con NetworkManager | No | No |
| Instalar Brave si falta | Con `install.sh` | Con el `.exe` | No |
| Actualizar | Desde Ajustes o con apt | Desde Ajustes | A mano; Ajustes avisa |
| Entrar sin contraseña y abrir ORVIA | Con `orvia-tv`, en Debian y Ubuntu | No | No |

La tabla describe lo que está programado. Lo que se ha comprobado es esto:

## Qué se ha probado (v0.11.0)

| | Estado |
|---|---|
| Pruebas e instaladores | Pasan en GitHub en los tres sistemas |
| `install.sh` y actualización con apt | Probados en Ubuntu, con la descarga real de Brave |
| Control, cursor, ventanas bloqueadas y recuperación | Probados en Linux con Brave 1.101 y páginas de prueba |
| Actualizar desde Ajustes | Probada con un servicio simulado; la actualización con apt, con la versión publicada |
| `orvia-tv` | Archivos y ajustes comprobados. Activado en una Toshiba con Debian 13, XFCE y LightDM. Con GDM, la pantalla quedó en negro en una máquina virtual y falta averiguar la causa |
| Brave residente, sesiones y música por MPRIS | Probado con Brave 1.101, páginas de prueba y el gestor de ventanas de XFCE, en X11; falta con cuentas reales |
| Puntero con zoom y pantalla escalada | Medido con Brave 1.101 a 80, 100 y 125 %, y escalas 1, 1,25 y 1,5 |
| Modo para iniciar sesión (solo de reserva) | Probado en Linux con una página de prueba; falta con Google |
| Cuenta regresiva, fotos, escenas, perfiles, noticias y deportes | Probados en Linux, con titulares y partidos reales; falta en Windows, macOS y la Toshiba |
| Netflix, Spotify y otras con cuenta | Sin probar de forma sistemática |
| Cambio de Wi-Fi y red propia | Probados con una red simulada; falta una tarjeta real |
| Windows: actualizar desde el instalador, sesión y música | Se prueban en GitHub en cada cambio, con Brave y una página de prueba; falta con cuentas reales |
| Uso diario en Windows y macOS | Sin probar |

## Mediciones de la v0.1.0

Son de la primera versión, antes de la pantalla de TV, y no representan a la actual. Las cifras de
memoria usan métricas distintas y no se pueden comparar entre sí.

| Sistema | WebView | Instalador | Memoria en reposo | CPU |
|---|---|---|---|---|
| Ubuntu 26.04.1, x86-64, Wayland | WebKitGTK 2.52.6 | `.deb`, 1,90 MiB | 262,6 MB (PSS) | ~0 % |
| Windows 11 Home, build 26300, x86-64 | WebView2 158.0.4370.45 | NSIS, 1,38 MiB | 87,8 MB (privada) | 0 s en 30 s (proceso principal) |

Equipo: ROG Strix G16 (Ryzen 9 8940HX, 16 GB, RTX 5060 + Radeon). Herramientas: Rust 1.101.0, Node
26.15.1 y npm 11.21.3.
