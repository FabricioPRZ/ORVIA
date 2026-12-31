# Pendientes

## Probar en equipos reales
- [ ] Toshiba: modo AP de su tarjeta, fluidez de la 0.11.0 con y sin movimiento, arranque sin GRUB y manejo de programas.
- [ ] `orvia-tv` con GDM: en una máquina virtual con Debian 13 la pantalla quedó en negro.
- [ ] La [guía de equipos](EQUIPO.md), con más componentes, cables y televisores.
- [ ] Buscadores de los servicios y páginas ancladas reales, con internet.
- [ ] Netflix, Spotify y YouTube en Brave normal, con cuenta.
- [ ] Uso en Windows con cuentas reales, la actualización con el `.msi` y la instalación de Brave con `winget`.
- [ ] Dictado con teclados de iPhone y Android.
- [ ] Uso en macOS.
- [ ] Medir de nuevo memoria, CPU y arranque; las cifras actuales son de la v0.1.0.

## Funciones
- [ ] Arranque automático en Windows, macOS y Fedora; en Debian y Ubuntu lo hace `orvia-tv`.
- [ ] ORVIA Studio y cambio de tema: en pausa; el tema queda fijo en liquid-glass.
- [ ] Instalar Brave en macOS.

## Proyecto
- [ ] Elegir una licencia. La extensión de anuncios usa listas GPL-3.0.
- [ ] Firmar los instaladores de Windows y macOS, y el repositorio de apt.

## Decisiones
- Los perfiles no llevan contraseña y comparten las cuentas de las apps web.
- El control no pide aprobación ni PIN: cualquiera en la red local puede usarlo.
- Las apps web se abren en Brave normal, sin DevTools ni otro bloqueador: así funcionan las sesiones y los videos.
- Se puede anclar cualquier página web, sin restricciones; el catálogo solo incluye servicios legales.
- La interfaz no usa morados.
