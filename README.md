<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="orvia-logo.svg">
    <img src="docs/img/orvia-logo-claro.svg" alt="ORVIA" width="420">
  </picture>
</p>

<p align="center">
  Convierte una computadora en una TV que se maneja desde el teléfono.<br>
  Linux, Windows y macOS.
</p>

<p align="center">
  <a href="https://github.com/FabricioPRZ/ORVIA/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/FabricioPRZ/ORVIA?label=versi%C3%B3n"></a>
  <a href="https://github.com/FabricioPRZ/ORVIA/actions/workflows/instaladores.yml"><img alt="Instaladores" src="https://github.com/FabricioPRZ/ORVIA/actions/workflows/instaladores.yml/badge.svg?branch=main"></a>
</p>

![Pantalla de inicio de ORVIA, con reloj, pronóstico, música y apps](docs/img/inicio.jpg)

## Qué hace

- **Pantalla de TV:** foto a pantalla completa, fila de apps y widgets de cristal que se adaptan al fondo.
- **Control desde el teléfono:** escaneas un QR y listo, sin instalar nada. Panel táctil, flechas, teclado y volumen.
- **Apps web en Brave:** Netflix, YouTube, Disney+, Spotify y más. También puedes anclar cualquier página.
- **Bloqueo de anuncios:** el que trae Brave. Se puede apagar.
- **Música de fondo:** sigue sonando al volver al inicio, con portada y controles.
- **Buscador:** escribe o dicta en el teléfono qué quieres ver o pega un enlace, y se abre en la TV.
- **Modo ambiente:** tus fotos y la hora a pantalla completa cuando nadie usa la TV.
- **Momentos:** cuenta regresiva con fuegos artificiales, fotos del teléfono a la TV y escenas de un toque.
- **Perfiles:** cada persona con sus apps, su fondo y sus widgets.
- **A tu gusto:** nieve, lluvia, luces o estrellas sobre el fondo, y colores, iconos y tarjetas a elegir.
- **Widgets:** noticias de tus temas, resultados de tus equipos, reloj, clima, pronóstico, calendario, pendientes, relojes del mundo, música, fotos y más, donde quieras y del tamaño que quieras.
- **Modo TV:** en Debian y Ubuntu, el equipo enciende directo en ORVIA, sin contraseñas.
- **Wi-Fi desde el teléfono:** en Linux, si la TV se queda sin red, crea la suya para que no pierdas el control.

## Cómo se ve

### En la TV

| Cuenta regresiva | Noticias, deportes y nieve |
| --- | --- |
| ![Mensaje ¡Feliz 2027! a pantalla completa con fuegos artificiales](docs/img/cuenta.jpg) | ![Inicio con nieve, un titular, el próximo partido de un equipo y el refrán del día](docs/img/noticias.jpg) |
| **Widgets donde quieras** | **Modo ambiente** |
| ![Calendario, pronóstico, sol y luna, relojes del mundo, pendientes y cuenta regresiva](docs/img/widgets.jpg) | ![Fondo a pantalla completa con la hora y la canción que suena](docs/img/ambiente.jpg) |
| **Cine: películas y series gratis** | **Ajustes** |
| ![Sección Cine, con ViX, Pluto TV, Tubi, Plex, Canela.TV y cine clásico](docs/img/cine.jpg) | ![Ajustes, con la búsqueda de actualizaciones y el bloqueo de anuncios](docs/img/ajustes.jpg) |

### En el teléfono

<p align="center"><img src="docs/img/telefono.webp" alt="El control en el teléfono: panel táctil, escenas, widgets y estilo" width="860"></p>

<p align="center"><sub>Panel táctil · Momentos · Widgets · Movimiento y estilo.</sub></p>

## Instalar

En Ubuntu, Debian, Mint y derivados:

```sh
curl -fsSL https://raw.githubusercontent.com/FabricioPRZ/ORVIA/main/install.sh | sudo sh
```

También instala Brave si falta. Para actualizar, en la TV: Ajustes › Buscar actualizaciones.

Para que un equipo dedicado entre sin contraseña y abra ORVIA al encenderse, usa
[`sudo orvia-tv on`](docs/INSTALAR.md#usar-el-equipo-solo-como-tv). La guía
[Dedicar un equipo a la TV](docs/EQUIPO.md) explica qué sistema y qué cables elegir según sus componentes.

Para Windows, macOS, Fedora y otros Linux, descarga el archivo de la
[última versión](https://github.com/FabricioPRZ/ORVIA/releases/latest) y sigue la
[guía de instalación](docs/INSTALAR.md).

## Empezar

1. Abre ORVIA en la computadora conectada a la TV.
2. Con el teléfono en la misma red, escanea el QR de arriba a la izquierda.
3. Desliza para elegir una app y toca para abrirla.

> [!IMPORTANT]
> El control no pide contraseña: cualquiera en tu red local puede usar la TV, cambiar su Wi-Fi o
> instalar programas del catálogo. Úsalo en una red de confianza.

## Documentación

| Documento | Para qué |
|---|---|
| [Instalar](docs/INSTALAR.md) | Cada sistema, requisitos, actualizar y desinstalar |
| [Dedicar un equipo a la TV](docs/EQUIPO.md) | Componentes, sistema operativo, cables, sonido y arranque automático |
| [Usar ORVIA](docs/USO.md) | El control, las apps, los widgets, el Wi-Fi y qué hacer si algo falla |
| [Desarrollo](docs/DESARROLLO.md) | Preparar el equipo, probar y publicar una versión |
| [Arquitectura](docs/ARQUITECTURA.md) | Cómo está hecho, la API local y la seguridad |
| [Plataformas](docs/PLATAFORMAS.md) | Qué funciona y qué se ha probado en cada sistema |
| [Pendientes](docs/PENDIENTES.md) | Lo que falta |
| [Cambios](CHANGELOG.md) | Novedades de cada versión |

## Desarrollo rápido

```sh
git clone https://github.com/FabricioPRZ/ORVIA.git
cd ORVIA/apps/desktop
npm install
npm run tauri dev
```

Antes hay que instalar Rust, Node y las [dependencias del sistema](docs/DESARROLLO.md#preparar-el-equipo).

## Hecho con

[Tauri 2](https://tauri.app), Rust, React y TypeScript. El clima viene de
[Open-Meteo](https://open-meteo.com), y las listas de anuncios, de
[AdGuard](https://github.com/AdguardTeam/AdguardFilters) (GPL-3.0).

ORVIA todavía no tiene licencia definida. Las marcas de las apps pertenecen a sus dueños, y cada
servicio necesita su propia cuenta.
