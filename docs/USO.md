# Usar ORVIA

## Conectar el teléfono

Escanea el QR de arriba a la izquierda o escribe en el navegador del teléfono la dirección que
aparece al lado. No hay que instalar nada ni aprobar nada en la TV. Pueden conectarse varios teléfonos.

Para tenerlo a mano, añade la página a la pantalla de inicio del teléfono. La dirección puede cambiar
si el router le da otra a la TV.

## Control

| Gesto o botón | En el inicio | Dentro de una app |
|---|---|---|
| Deslizar un dedo | Cambia de app o widget | Mueve el cursor |
| Tocar | Abre | Hace clic |
| Deslizar dos dedos | — | Sube o baja la página |
| Flechas y OK | Igual que deslizar y tocar | Teclas de flecha e Intro |
| Atrás | Cierra el panel abierto | Sale de pantalla completa o vuelve atrás; en una ventana nueva, la cierra |
| Inicio | Vuelve al inicio | Cierra la app; la música sigue sonando |
| Pausa | Pausa la música de fondo | Pausa o reproduce |
| Teclado | — | Escribe en la TV |

El volumen es el del equipo. También puedes usar un teclado conectado: flechas, Intro, Esc y F11 para
pantalla completa.

### Buscar

Escribe en **Buscar** y elige dónde: salen los servicios de tu fila que tienen buscador, y YouTube. Si pegas un
enlace, **Abrir** lo muestra en la TV sin añadirlo a la fila.

### En las páginas que añadiste tú

Se abren en Brave tal cual, así que ORVIA no ve qué hay en pantalla y cambian dos cosas:

- **Atrás** vuelve a la página anterior. Para salir de un video está **Salir de pantalla completa**.
- Si se abre otra pestaña, **Cerrar pestaña** vuelve a la tuya. Al cerrar la última, vuelves al inicio.

## Apps

En **Apps** puedes:

- **Anclar una página web:** escribe la dirección y un nombre. Vale cualquier página, también una de
  tu red, como `http://192.168.1.5:8096`.
- **Añadir del catálogo:** series y películas, música y juegos.
- **Instalar programas** como VLC, Kodi, Jellyfin o Steam (Linux con Flatpak).
- **Añadir programas** que ya tiene el equipo.
- **Ordenar y quitar.** Caben 24 apps.

**Cine** reúne servicios gratuitos: ViX, Pluto TV, Tubi, Plex, Canela.TV y cine clásico de Internet
Archive. La oferta cambia según el país y algunos llevan anuncios.

![Cine](img/cine.jpg)

### Iniciar sesión

En Netflix, Disney+ y la mayoría basta con abrir la app y entrar. Google no permite iniciar sesión en un
navegador controlado por otro programa («Es posible que este navegador no sea seguro»). Para YouTube y todo
lo que use tu cuenta de Google:

1. Abre la app y, en el teléfono, pulsa **Iniciar sesión**. La página se abre de nuevo sin ese control.
2. Entra con tu cuenta, usando el panel táctil y el teclado del teléfono. También sirven un ratón y un teclado
   conectados al equipo.
3. Pulsa **Listo, ya entré**. ORVIA recupera el control y la sesión se conserva.

En este modo no hay bloqueador propio. Las páginas que añadiste tú no lo necesitan. El modo requiere el mismo permiso que
[manejar programas](INSTALAR.md#requisitos).

ORVIA usa su propio perfil de Brave, separado del tuyo, así que hay que iniciar sesión una vez. Las
apps de música usan otro perfil para seguir sonando mientras abres otra cosa.

La primera vez, Brave descarga el componente que piden Netflix, Spotify y similares. Si no reproducen,
cierra la app desde el teléfono y vuelve a abrirla.

### Anuncios

Brave bloquea la mayoría, y ORVIA añade las listas de AdGuard general y de español y portugués. Si
una página abre sola una ventana de otro sitio, ORVIA la cierra y el teléfono ofrece **Abrir** durante
20 segundos, por si la querías. Las ventanas para iniciar sesión con Google, Apple, Microsoft o
Facebook sí se permiten.

Las páginas que añades a mano y los enlaces se abren en Brave normal, solo con el bloqueo que trae Brave: muchas
no reproducen si notan otro bloqueador. Si falta el permiso para [manejar programas](INSTALAR.md#requisitos), se
abren como las demás.

Si algo no se reproduce, apaga **Bloquear anuncios** en los ajustes de la TV o en la pestaña Apps del
teléfono, y vuelve a abrir la app. Se apaga todo: lo de ORVIA, lo de Brave y el cierre de ventanas.

No se pueden quitar todos: algunas páginas los meten dentro del propio video, y el plan gratuito de
Spotify tiene anuncios de audio.

## Pantalla

- **Widgets:** arrástralos en la miniatura. Al tocar uno eliges tamaño y si lleva fondo de cristal.
- **Clima, Pronóstico y Sol y luna:** comparten la ciudad que elijas en cualquiera de ellos.
- **Relojes del mundo:** hasta 4 ciudades.
- **Pendientes:** hasta 12 cosas. Se añaden y se marcan desde el teléfono.
- **Calendario:** marca el día de hoy y la fecha de **Cuenta atrás**.
- **Fotos:** hasta 20. Al elegirlas, arrastra y amplía cada una para encuadrarla.
- **Música:** muestra lo que suena en Spotify, YouTube Music, Apple Music o Deezer.
- **Fondo:** hay seis incluidos, o usa una foto tuya: arrástrala y pellizca para encuadrarla. Una silueta
  muestra dónde quedarán los widgets y las apps.
- **Modo ambiente:** tras 5 minutos sin usar el inicio, muestra tus fotos y la hora a pantalla completa.
  Cualquier botón lo quita. **Ver ahora** lo abre al momento.

## Wi-Fi (Linux)

En **Wi-Fi** eliges la red de la TV. Después conecta el teléfono a la misma red y escanea el QR nuevo.
Las redes de empresa, que piden usuario, no se admiten.

Con **Crear una red propia** activado, cuando la TV se queda sin conexión:

1. Si el Wi-Fi está apagado, ORVIA lo enciende a los 8 segundos.
2. Espera 25 segundos por si vuelve tu red de siempre.
3. Si no vuelve, crea la red **ORVIA** y muestra dos QR: uno para conectarte y otro para abrir el
   control. Desde ahí puedes elegir otra red.

Si ningún teléfono usa la red propia, cada 3 minutos la suelta un momento para buscar la de siempre.

## Ajustes de la TV

Están al final de la fila de apps:

- **Buscar actualizaciones:** si hay una versión nueva, pregunta antes de instalarla. En Debian, Ubuntu y
  Mint la instala, muestra una pantalla de espera y vuelve a abrir ORVIA. En los demás abre la descarga.
- **Bloquear anuncios:** lo enciende o lo apaga en todas las apps web.
- **Pantalla completa.**

## Velocidad

En Linux con X11 y memoria libre, Brave se queda preparado en segundo plano y las apps abren antes. La
primera, si la abres nada más encender, tarda más. En equipos modestos, baja la calidad del video a 720p;
[aquí](EQUIPO.md#2-comprueba-si-alcanza) está qué conviene mejorar.

## Si algo falla

| Problema | Qué hacer |
|---|---|
| El teléfono no abre la dirección | Comprueba que ambos estén en la misma red, no en la de invitados, y [abre el puerto 8787](INSTALAR.md#requisitos) |
| «Sin conexión» en la TV | Conéctala a una red local. ORVIA solo usa direcciones privadas |
| Una página no responde | Espera: ORVIA la recarga a los 20 segundos si la estás usando. Si no, pulsa Inicio y ábrela otra vez |
| Netflix o Spotify no reproducen | Ciérrala y ábrela de nuevo. Revisa en los ajustes de la TV qué navegador usa |
| No hay imagen o sonido en la TV | Mira [cables y sonido](EQUIPO.md#si-algo-falla) |
| Un programa no se maneja desde el teléfono | Revisa los permisos en [Requisitos](INSTALAR.md#requisitos) |
| No se crea la red propia | Tu tarjeta quizá no admite modo AP: [cómo comprobarlo](INSTALAR.md#requisitos) |
| Otra cosa | Abre un [reporte](https://github.com/FabricioPRZ/ORVIA/issues) con el último archivo de [registro](INSTALAR.md#tus-datos) |

Los ajustes tienen copia de seguridad automática: si el archivo se daña, ORVIA recupera la del último
arranque.
