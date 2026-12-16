# Fondos animados en Elisio — diseño

Fecha: 2026-12-16. Autor del pedido: Julián. Estado: borrador para aprobación.

## Para qué

Julián usa Lively Wallpaper (Microsoft Store, 2.7.1) para tener fondos animados en el escritorio. Quiere esas mismas funciones **dentro de Elisio**, sin que Elisio dependa de Lively ni se conecte a él. Elisio tendrá su propia biblioteca. La biblioteca actual de Lively (125 MB) se copia una sola vez a la de Elisio.

## Qué hace Lively (lo que se replica)

Lively es de código abierto (GPL-3.0, igual que Elisio). Hace dos cosas:

1. Pone una ventana **detrás de los íconos del escritorio** (se engancha a `Progman`/`WorkerW`).
2. Dentro de esa ventana corre un fondo: video, GIF, página web, transmisión de YouTube, o una aplicación (Unity/Godot).

Alrededor de eso ofrece: biblioteca con miniaturas, agregar fondos desde archivo o enlace, **propiedades por fondo** (sliders, colores, listas, definidos en `LivelyProperties.json`), pausa automática, volumen, ajuste de pantalla (llenar, ajustar, estirar), reenvío del ratón al fondo y una API de JavaScript para los fondos web.

## Biblioteca de Julián (lo que debe funcionar sí o sí)

- 5 videos MP4 (uno de 3840x2160) y 1 transmisión de YouTube con tiempo de inicio (`https://youtu.be/...&t=582`).
- 12 fondos web. Usan esta parte de la API de Lively:
  - `livelyPropertyListener` (propiedades): Fluids, Rain, Triangles & Light, The Hill, Living Room, Music Tunnel, Matrix Rain Customizable, Music TV.
  - `livelyAudioListener` (espectro de audio): Fluids, Living Room, Music TV.
  - `livelyCurrentTrack` (canción que suena): Living Room, Music Tunnel, Music TV.
  - `livelySystemInformation` (CPU, RAM, red): Simple System.
  - `livelyWallpaperPlaybackChanged` (aviso de pausa): Fluids, Music Tunnel.
  - Sin API: Medusae, Periodic Table, Parallax.js.

## Metas

- Poner como fondo un video, GIF, página web o enlace de YouTube, detrás de los íconos.
- Los 12 fondos web y los 6 videos/transmisiones de hoy funcionan igual que en Lively.
- Biblioteca propia de Elisio, con miniaturas, y botón para **importar desde Lively** (copia los archivos, no queda enlazada).
- Propiedades por fondo (leer `LivelyProperties.json`, pintar los controles, guardar los valores).
- Pausar cuando otra ventana tapa el escritorio o hay un juego/pantalla completa; opcional pausar con batería.
- Volumen y silencio.
- Un panel «Fondos» en la barra de pestañas del notch, y una sección en Ajustes.

## No metas

- Fondos de tipo aplicación (Unity, Godot, EXE). Son lo más pesado y Julián no tiene ninguno.
- Tienda o descarga de fondos de internet. Solo agregar por archivo o enlace.
- Varios monitores (Julián tiene uno, 1920x1080 al 125 %). Se deja preparado pero no se prueba.
- Protector de pantalla, atajos de teclado globales, línea de comandos de Lively.

## Anti-metas (sería un fracaso aunque «funcione»)

- Que Elisio lea o escriba la carpeta de Lively después de la importación.
- Que el fondo gaste procesador o batería sin que se vea (debe pausarse cuando está tapado).
- Que al cerrar Elisio quede una ventana huérfana o un fondo negro en el escritorio.
- Que se pierdan los íconos del escritorio o se pueda hacer clic en ellos con dificultad.

## Restricciones

- Elisio es Tauri 2 (Rust + WebView2) sobre Windows 11 (build 26300). La estructura de `Progman`/`WorkerW` cambió en Windows 11 24H2; hay que probar en este equipo, no solo seguir una receta vieja.
- No tocar el ratón de Julián al probar; se usan capturas de pantalla (ver lo hecho con el notch).
- Los datos de Julián (rutas, nombres) no van al repositorio público.
- Los 12 fondos web de la biblioteca pueden traer licencias propias; al importar se conservan sus archivos `license`.

## Enfoques considerados

- **A. Todo dentro de Elisio con WebView2.** Una ventana Tauri sin bordes, enganchada detrás de los íconos, reproduce video (`<video>`), GIF, páginas web y YouTube. Un solo programa, ya cubre toda la biblioteca. Límite: códecs raros (HEVC) pueden fallar.
- **B. Reproductor aparte (mpv), como Lively.** Más formatos y menos procesador con video pesado, pero ~100 MB extra, un proceso más que vigilar, y las páginas web siguen necesitando WebView2 (dos sistemas).
- **C. Empezar con A y, si algún video no se ve, sumar B.** Misma base que A.

Julián pidió recomendación; se va con **A, abierta a C**. Decisión de Claude, no de Julián.

## Diseño (A)

**Ventana de fondo.** Ventana Tauri nueva, `wallpaper`, sin bordes, sin barra de tareas, que no toma el foco, del tamaño del monitor. Al crearla se engancha detrás de los íconos (Rust, crate `windows`, usando `FindWindow("Progman")`, el mensaje `0x052C` para crear `WorkerW` y `SetParent`). Al salir de Elisio se destruye. Si Windows reinicia el Explorador, Elisio detecta que la ventana se perdió y la vuelve a enganchar.

**Tipos de fondo.** Cada fondo es una carpeta con un `LivelyInfo.json` (se conserva el mismo formato, para que importar sea copiar):
- `video` / `gif`: página interna con `<video loop muted>` o `<img>`, con ajuste (llenar, ajustar, estirar).
- `web`: la ventana carga el `index.html` del fondo desde la carpeta de la biblioteca.
- `youtube`: Elisio usa yt-dlp para sacar el enlace directo de video y lo reproduce como un video; guarda el tiempo de inicio. yt-dlp se descarga la primera vez que se necesita, a la carpeta de datos de Elisio.

**API para fondos web.** Se inyecta un script que define lo que los fondos de Julián esperan: `livelyPropertyListener(nombre, valor)` al cargar y al cambiar una propiedad, `livelyAudioListener(arreglo)` con el espectro de audio del sistema (Rust, WASAPI, ya hay `Win32_Media_Audio` en Elisio), `livelyCurrentTrack(json)` con la canción (Elisio ya lee los controles multimedia del sistema para el reproductor), `livelySystemInformation(json)` con CPU/RAM/red, y `livelyWallpaperPlaybackChanged(json)` en pausa y reanudación.

**Ratón.** La ventana queda detrás de los íconos y no recibe clics. Para los fondos interactivos (Fluids, Parallax) se reenvía la posición del ratón y los clics hechos sobre el escritorio vacío. Solo si el fondo lo pide.

**Pausa.** Cada segundo se mira si algo tapa el escritorio (ventana maximizada o pantalla completa en el monitor del fondo). Si sí, se pausa (video en pausa; web con `visibilitychange` + aviso `livelyWallpaperPlaybackChanged`). Con batería baja, opcional.

**Biblioteca.** Carpeta `%LOCALAPPDATA%\Elisio\fondos\` (una subcarpeta por fondo, con `LivelyInfo.json`, miniatura y archivos). Importar desde Lively copia de `...\Lively Wallpaper\Library\wallpapers` y `...\SaveData\wptmp`. Agregar por archivo: se copia el archivo y se crea el `LivelyInfo.json`. Agregar por enlace: crea un fondo `youtube`. Valores de propiedades guardados en un `settings` por fondo, no dentro de la carpeta importada.

**Interfaz.** Pestaña «Fondos» en el notch: cuadrícula de miniaturas, clic para poner, botón «+» (archivo, enlace, importar de Lively), botón de pausa/silencio. Propiedades de un fondo en un panel desplegable. Sección «Fondos» en Ajustes: volumen, ajuste de pantalla, reglas de pausa, iniciar fondo con Elisio.

**Textos.** Todo en español primero (el idioma de Julián); se agregan las claves a las demás traducciones de Elisio con el texto en inglés.

**Pruebas.** Reglas puras (elegir fondo, pausa, leer `LivelyInfo.json`/propiedades, tiempo de YouTube) con pruebas automáticas, como la mascota. El enganche a `WorkerW` y el aspecto final se verifican con capturas de pantalla.

## Lo que se deja al constructor

Estructura exacta de archivos y módulos, nombres de comandos Tauri, cómo medir «ventana que tapa» en detalle, formato del script de la API, diseño visual de la cuadrícula, y el orden de construcción en el plan.

## Decisiones de Claude tras la revisión (2026-12-16)

Un revisor leyó este documento como constructor y preguntó lo siguiente. Ninguna respuesta cambia lo que Julián pidió, así que las resolvió Claude. Si Julián no está de acuerdo con alguna, se cambia.

1. **Seguridad de las páginas web importadas.** La ventana del fondo **no tiene acceso a Tauri ni a Rust** (sin capacidades ni IPC). Sus archivos se sirven por un protocolo propio (`fondo://`) que solo lee dentro de la carpeta de ese fondo. Elisio le pasa los datos (propiedades, audio, canción, sistema) inyectando JavaScript desde afuera. Así un fondo de terceros no puede tocar el equipo.
2. **Audio.** Captura del **audio que sale por los parlantes** (WASAPI en modo loopback del dispositivo de salida), no del micrófono. El formato de `livelyAudioListener` (tamaño y escala del arreglo) se lee del código de Lively y de los propios fondos de Julián (Fluids, Living Room, Music TV) al construirlo; se verifica con el fondo Music TV.
3. **Códecs.** De los 5 videos de Julián, 4 son H.264 (dos en 4K) y **Appa es HEVC 4K a 60 cuadros**. Primera tarea de construcción: probar los 5 en WebView2. Si un video no se reproduce (como puede pasar con HEVC), Elisio lo **convierte a H.264 con ffmpeg al importarlo** (Julián ya lo tiene instalado; si no, se descarga como yt-dlp). Esto reemplaza al mpv de la opción C: mpv queda fuera del primer lanzamiento.
4. **Ratón.** Sin ganchos de ratón de bajo nivel (los antivirus los marcan). Se lee la posición con `GetCursorPos` y el clic con `GetAsyncKeyState`, unas 60 veces por segundo y solo cuando el fondo activo es interactivo. Se reenvía únicamente si el punto está sobre el escritorio (la ventana bajo el cursor es el escritorio y no otra ventana). En la primera versión, un clic sobre un ícono también se reenvía; se afina después si molesta.
5. **yt-dlp.** Si ya está instalado en el equipo (Julián lo tiene), se usa; si no, se baja de los lanzamientos oficiales de GitHub a la carpeta de datos de Elisio. Los enlaces directos caducan: se vuelven a pedir cuando el video falla o cada hora. Si no hay internet, se muestra el último cuadro o un aviso, sin cerrar el fondo.
6. **Arranque y publicación.** El fondo de la última sesión se pone solo al abrir Elisio (que ya arranca con Windows), con un interruptor en Ajustes para apagarlo. En el GitHub público **no va ningún fondo ni dato de Julián**: las pruebas usan archivos sintéticos y la biblioteca vive solo en `%LOCALAPPDATA%\Elisio\fondos`.
7. **Si no se logra enganchar detrás de los íconos** en Windows 11 build 26300: se prueba primero la estructura nueva (ventana hija de `Progman`, 24H2) y luego la clásica (`WorkerW`). Si ambas fallan, **no hay plan B con una ventana normal en el fondo**, porque taparía los íconos; se detiene la construcción y se le avisa a Julián.
