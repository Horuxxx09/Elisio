# Fondos animados en Elisio: plan de construcción

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Elisio pone un video, GIF, página web o enlace de YouTube como fondo del escritorio, detrás de los íconos, con biblioteca propia y las mismas funciones que Lively Wallpaper que Julián usa hoy.

**Architecture:** Una ventana Tauri nueva, `wallpaper`, sin permisos de IPC, se engancha detrás de los íconos. Carga `wallpaper.html`, que dibuja el fondo: `<video>`/`<img>` para los medios y un `<iframe>` hacia el protocolo propio `fondo://` para las páginas web. Rust sirve los archivos del fondo, les inyecta un «shim» que imita las funciones de Lively (`livelyPropertyListener`…) y empuja datos (propiedades, audio, canción, sistema, ratón, pausa) llamando a `eval` en la ventana. La lógica va en Rust con `cargo test`; la interfaz (pestaña «Fondos» y Ajustes) en React.

**Tech Stack:** Tauri 2.11 + Rust (crate `windows` 0.62, `rustfft` ya incluido), React 19 + TypeScript, `bun test`, ffmpeg/ffprobe y yt-dlp como programas externos.

**Spec:** `docs/superpowers/specs/2026-12-16-fondos-animados-design.md`

## Global Constraints

- La ventana `wallpaper` **no** aparece en `src-tauri/capabilities/default.json` (sin IPC). Todo dato le llega por `WebviewWindow::eval`.
- Archivos de un fondo solo por `fondo://`, que nunca sale de la carpeta de ese fondo.
- Sin ganchos de ratón de bajo nivel: `GetCursorPos` + `GetAsyncKeyState`, ~60 veces por segundo y solo con un fondo web activo y sin pausa.
- Sin fondos de tipo aplicación (Unity, Godot, EXE): se listan como «no compatible».
- Biblioteca propia en `%LOCALAPPDATA%\Elisio\fondos\<id>\`. Importar desde Lively **copia** una vez y no vuelve a leer la carpeta de Lively. Valores de propiedades en `%LOCALAPPDATA%\Elisio\fondos-valores\<id>.json`.
- Ningún fondo, ruta ni dato de Julián en el repositorio. Las pruebas usan archivos sintéticos creados en carpetas temporales.
- Claves nuevas con prefijo `bloom-`: `bloom-wallpaper-current` (`""`), `bloom-wallpaper-autostart` (`"true"`), `bloom-wallpaper-volume` (`"0"`, de 0 a 100), `bloom-wallpaper-fit` (`"fill"`; `fill`, `fit` o `stretch`), `bloom-wallpaper-pause-battery` (`"false"`).
- Todo texto visible por `t()`, con entradas en `en.json` y `es.json` (`bun run i18n:check` debe pasar).
- Dependencia nueva permitida: `sha2` (verificar yt-dlp). Nada más.
- Sin commits: no se hacen commits si Julián no los pide. Al terminar se actualiza `%LOCALAPPDATA%\Elisio\cambios-sobre-bloom-3.11.0.patch`.
- `bun` no está en el PATH: añadir `%LOCALAPPDATA%\Microsoft\WinGet\Packages\Oven-sh.Bun_*\bun-windows-x64` y `%USERPROFILE%\.cargo\bin`. Pruebas de Rust: `cargo test --manifest-path src-tauri/Cargo.toml wallpaper`. Compilar: `bun run tauri build --no-bundle` en segundo plano, con la salida a un registro.
- No mover el ratón de Julián al probar: verificar con capturas de pantalla (`CopyFromScreen`, píxeles físicos, pantalla 1920x1080 al 125 %).
- Si el enganche de la Tarea 1 falla con las dos estructuras, **parar y avisar a Julián**; no hay plan B con ventana normal.

## Review Focus

1. **El Explorador de Windows se reinicia** (se cierra o se cuelga): el fondo debe volver solo, no quedar un rectángulo negro. → `needs_reattach` (Tarea 1).
2. **Pantalla al 125 %:** la ventana cubre los píxeles físicos y el ratón llega al fondo en píxeles CSS correctos. → `monitor_window_rect` (Tarea 1) y `to_css_point` (Tarea 11).
3. **Rutas con `..`, enlaces o nombres con espacios y tildes en `fondo://`:** nunca sale de la carpeta; los nombres con `%20` se abren. → pruebas de `resolve_path` (Tarea 4).
4. **`LivelyInfo.json` roto o propiedades de tipo desconocido:** el fondo se muestra como «no compatible» o sin ese control, sin tumbar la lista. → `parse_info` y `parse_properties` (Tareas 2 y 3).
5. **Sin internet o yt-dlp ausente / enlace de YouTube caducado:** aviso en el panel y el último cuadro sigue; no se cierra el fondo. → `ytdlp_args`, `needs_refresh` (Tarea 7).

---

### Task 1: Enganchar una ventana detrás de los íconos

Es el mayor riesgo: se hace primero. Termina con un fondo de color liso detrás de los íconos.

**Files:**
- Create: `src-tauri/src/wallpaper_attach.rs`, `wallpaper.html` (raíz, junto a `settings.html`)
- Modify: `src-tauri/src/main.rs` (`mod wallpaper_attach;`, comandos), `src-tauri/tauri.conf.json` (ventana `wallpaper`, `create: false`, sin bordes, `skipTaskbar`, `focus: false`, `shadow: false`, `alwaysOnTop: false`), `vite.config.ts` (entrada `wallpaper.html`, como `settings.html`)
- Test: en el mismo `wallpaper_attach.rs`, `#[cfg(test)]`

**Interfaces:**
- Produces:
  ```rust
  pub enum AttachStrategy { ProgmanChild, WorkerW }
  pub struct DesktopTree { pub progman: isize, pub defview_in_progman: bool,
      pub workerw_behind_defview: Option<isize> }
  pub fn pick_strategy(tree: &DesktopTree) -> Option<AttachStrategy>
  pub fn needs_reattach(current_parent: isize, progman: isize, expected: Option<isize>) -> bool
  pub fn monitor_window_rect(monitor: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) // x, y, ancho, alto en px físicos
  pub fn attach(hwnd: isize) -> Result<AttachStrategy, String>
  pub fn read_desktop_tree() -> DesktopTree
  // comandos Tauri
  #[tauri::command] pub fn wallpaper_probe_attach(app: AppHandle) -> Result<String, String> // crea la ventana, color liso, devuelve la estrategia usada
  ```

- [ ] **Step 1: Pruebas.** `pick_strategy` da `ProgmanChild` si `defview_in_progman` (Windows 11 24H2 y posteriores), `WorkerW` si no y hay `workerw_behind_defview`, `None` si ninguna. `needs_reattach(0, p, _)` es `true` (ventana sin padre), es `true` si `current_parent != progman` y `current_parent != expected`, y `false` si coincide. `monitor_window_rect((0,0,1920,1080)) == (0,0,1920,1080)` y con monitor secundario `(-1920,0,1920,1080)` conserva el signo.
- [ ] **Step 2: Correr** `cargo test ... wallpaper_attach` y ver que fallan.
- [ ] **Step 3: Implementar las funciones puras.**
- [ ] **Step 4: Implementar `read_desktop_tree` y `attach`:** `FindWindowW("Progman")`; enviar el mensaje `0x052C` a `Progman` para crear `WorkerW`; recorrer ventanas con `EnumWindows` buscando `SHELLDLL_DefView`. Con `ProgmanChild`: `SetParent(hwnd, progman)` y colocar la ventana al fondo del orden (`SetWindowPos` con `HWND_BOTTOM`, sin activar). Con `WorkerW`: `SetParent` al `WorkerW` que está detrás del `DefView`. Quitar `WS_EX_APPWINDOW`, poner `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`.
- [ ] **Step 5: `wallpaper_probe_attach`:** crea la ventana `wallpaper` desde la config con `wallpaper.html?probe=1` (página de color liso azul), la engancha y devuelve la estrategia. Un hilo vigila cada 2 s con `needs_reattach` y vuelve a enganchar si el Explorador se reinició. `RunEvent::Exit` destruye la ventana.
- [ ] **Step 6: Verificar a mano.** Compilar y correr; ejecutar el comando; con `CopyFromScreen` del escritorio comprobar (a) el fondo azul se ve, (b) los íconos siguen encima, (c) `taskkill /f /im explorer.exe` y volver a lanzarlo: el azul vuelve en menos de 5 s, (d) cerrar Elisio desde la bandeja y el azul desaparece. Si falla (a) con las dos estrategias, **parar**.

---

### Task 2: Biblioteca de fondos (formato, lista, importar de Lively, agregar)

**Files:**
- Create: `src-tauri/src/wallpaper_library.rs`
- Modify: `src-tauri/src/main.rs` (mod y comandos)
- Test: `wallpaper_library.rs`, `#[cfg(test)]`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
  pub enum WallpaperKind { Web, Video, Gif, Picture, Youtube, Unsupported }
  #[derive(Serialize, Deserialize, Clone, Debug)]
  pub struct WallpaperEntry { pub id: String, pub title: String, pub kind: WallpaperKind,
      pub file_name: String, pub thumbnail: Option<String>, pub start_seconds: Option<u32> }
  pub fn parse_info(id: &str, json: &str) -> Result<WallpaperEntry, String>
  pub fn kind_from_lively_type(t: i64) -> WallpaperKind // 1,2,3 -> Web; 7 -> Video; 8 -> Gif; 11 -> Picture; 10 -> Youtube; el resto -> Unsupported
  pub fn library_dir() -> PathBuf                // %LOCALAPPDATA%\Elisio\fondos
  pub fn list(dir: &Path) -> Vec<WallpaperEntry>   // ignora carpetas rotas
  pub fn import_from_lively(src_roots: &[PathBuf], dest: &Path) -> ImportReport // { copied: u32, skipped: u32, unsupported: Vec<String> }
  pub fn add_file(dest: &Path, file: &Path) -> Result<WallpaperEntry, String>   // video, gif o imagen
  pub fn add_youtube(dest: &Path, url: &str) -> Result<WallpaperEntry, String>
  pub fn remove(dest: &Path, id: &str) -> Result<(), String>
  // comandos: wallpaper_list, wallpaper_import_lively, wallpaper_add_file(path), wallpaper_add_youtube(url), wallpaper_remove(id)
  ```
  La carpeta de un fondo guarda `LivelyInfo.json` (mismo formato que Lively; campos `Title`, `Type`, `FileName`, `Thumbnail`). Los de enlace llevan la URL en `FileName`. `start_seconds` sale de `t=` / `start=` de la URL.

- [ ] **Step 1: Pruebas** con carpetas temporales sintéticas: `parse_info` de Type 7 → `Video`, 10 → `Youtube` con `start_seconds == Some(582)` para `https://youtu.be/xxxxxxxxxxx?si=a&t=582`, 5 (Unity) → `Unsupported`; JSON roto → `Err`; `list` salta una carpeta con JSON roto y devuelve las demás; `import_from_lively` copia carpetas de las dos raíces (`wallpapers` y `SaveData/wptmp`), conserva `license*`, devuelve `unsupported` con el título de un Unity sintético y no escribe nada en `src_roots`; importar dos veces no duplica (`skipped`); `add_file` de un `.mp4` falso crea carpeta con `LivelyInfo.json` de Type 7; `remove` borra la carpeta y rechaza un id con `..`.
- [ ] **Step 2: Correr y ver fallar.**
- [ ] **Step 3: Implementar.** Id = nombre de la carpeta; para agregados, `slug-título-hex8`. Miniatura: la que traiga el fondo (`Thumbnail`/`lively_t.jpg`/`.jpg` suelto); si no hay, ninguna (la interfaz pone un icono).
- [ ] **Step 4: Correr y ver pasar.**
- [ ] **Step 5: Verificar con la biblioteca real de Julián** (solo lectura de Lively): ejecutar `wallpaper_import_lively` desde un binario de prueba o el panel; esperado: 12 web + 5 video + 1 YouTube copiados (18), 0 no compatibles, y la carpeta de Lively sin cambios (comparar fechas de modificación antes y después).

---

### Task 3: Propiedades de los fondos

**Files:**
- Create: `src-tauri/src/wallpaper_properties.rs`
- Modify: `src-tauri/src/main.rs`
- Test: `wallpaper_properties.rs`, `#[cfg(test)]`

**Interfaces:**
- Consumes: `library_dir()`.
- Produces:
  ```rust
  #[derive(Serialize, Clone, Debug)]
  pub enum PropKind { Slider { min: f64, max: f64, step: f64 }, Checkbox, Color,
      Dropdown { items: Vec<String> }, Textbox, Label }
  #[derive(Serialize, Clone, Debug)]
  pub struct Property { pub name: String, pub kind: PropKind, pub text: String, pub value: serde_json::Value }
  pub fn parse_properties(json: &str) -> Result<Vec<Property>, String>  // tipos desconocidos se omiten
  pub fn merge_values(props: &mut [Property], saved: &serde_json::Map<String, serde_json::Value>)
  pub fn listener_args(p: &Property) -> (String, serde_json::Value) // color -> "#rrggbb"; dropdown -> índice; checkbox -> bool
  pub fn values_path(id: &str) -> PathBuf
  // comandos: wallpaper_properties(id) -> Vec<Property> (con valores guardados), wallpaper_set_property(id, name, value)
  ```
  `wallpaper_set_property` guarda en `fondos-valores\<id>.json` y, si ese fondo está activo, empuja `{"t":"prop","name","value"}` (Tarea 5).

- [ ] **Step 1: Pruebas:** `parse_properties` con un `LivelyProperties.json` sintético (un slider, un color `"1 0 0"` → `"#ff0000"`, un checkbox, un dropdown, un tipo `"filePicker"`) devuelve 4 propiedades (omite el desconocido); JSON vacío `{}` → lista vacía; `merge_values` pisa el valor por defecto y ignora nombres que no existen; `listener_args` de un dropdown con valor `2` da `("nombre", 2)`.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar. Step 4: Correr y ver pasar.**
- [ ] **Step 5:** Leer los 8 `LivelyProperties.json` reales de Julián (solo lectura) y anotar en el código, como comentario, la lista de tipos que aparecen; si hay alguno distinto de los seis soportados, agregarlo a `PropKind` con su prueba.

---

### Task 4: Protocolo `fondo://` y shim de Lively

**Files:**
- Create: `src-tauri/src/wallpaper_protocol.rs`, `src-tauri/src/wallpaper_shim.js` (se incluye con `include_str!`)
- Modify: `src-tauri/src/main.rs` (`register_uri_scheme_protocol("fondo", …)`), `tauri.conf.json` (CSP: permitir `fondo:` y `http://fondo.localhost` como `frame-src`, `media-src`, `img-src`)
- Test: `wallpaper_protocol.rs`

**Interfaces:**
- Consumes: `library_dir()`.
- Produces:
  ```rust
  pub fn resolve_path(root: &Path, url_path: &str) -> Option<PathBuf>   // None si sale de root o no existe
  pub fn parse_range(header: &str, len: u64) -> Option<(u64, u64)>       // inclusive; None si no es válido
  pub fn inject_shim(html: &str) -> String                                // añade <script src="/__elisio_shim.js"> tras <head>
  pub fn mime_for(path: &Path) -> &'static str
  pub fn route_report(query: &str) -> Option<ReportKind>   // "kind=stream-error" -> StreamError; lo demás None
  ```
  La ruta especial `/__report?kind=...` no sirve archivos: avisa al módulo de YouTube (Tarea 7) y responde `204`.
  La URL de un fondo es `fondo://localhost/<id>/<archivo>` (en Windows, `http://fondo.localhost/<id>/<archivo>`). El shim define en `window`: escucha `message` del padre y llama a `livelyPropertyListener(name, value)`, `livelyAudioListener(array)`, `livelyCurrentTrack(json)`, `livelySystemInformation(json)`, `livelyWallpaperPlaybackChanged(json)`, y reenvía `mousemove`/`mousedown`/`mouseup`/`click` sintéticos al `document`. Los formatos exactos (nombres de campos del JSON de la canción y del sistema, tamaño del arreglo de audio) se leen del código de los fondos reales de Julián (Music TV, Simple System, Music Tunnel) y de Lively, y se anotan en el shim.

- [ ] **Step 1: Pruebas:** `resolve_path(root, "id/../../x")` → `None`; `"id/a%20b.html"` abre `a b.html`; un archivo con tilde (`canción.mp3`) por `%C3%B3`; ruta absoluta (`C:/x`) → `None`; un enlace simbólico que apunta fuera de `root` → `None`. `parse_range("bytes=0-99", 1000) == Some((0,99))`, `"bytes=900-"` → `(900,999)`, `"bytes=2000-"` → `None`, `"bytes=-100"` → `(900,999)`. `inject_shim` inserta una sola vez aun si el HTML trae dos `<head>` en comentarios, y funciona sin `<head>` (lo pone al principio). `mime_for` de `.mp4`, `.webm`, `.js`, `.json`, `.woff2`, `.gif`. `route_report("kind=stream-error") == Some(ReportKind::StreamError)` y `route_report("kind=otra")` → `None`.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar** (respuesta `206` con `Content-Range` si hay `Range`, `200` si no; `index.html` y cualquier `.html` pasan por `inject_shim`; el resto, bytes tal cual). **Step 4: Correr y ver pasar.**
- [ ] **Step 5: Verificar a mano** abriendo `http://fondo.localhost/<id-de-Rain>/index.html` desde una ventana de prueba y viendo que carga sus archivos.

---

### Task 5: Página del fondo y reproductor (video, GIF, imagen, web)

**Files:**
- Create: `src/wallpaper/player.ts`, `src/wallpaper/wallpaper-main.tsx` (o `.ts`), `src/wallpaper/types.ts`, `src-tauri/src/wallpaper.rs`
- Modify: `wallpaper.html` (carga `wallpaper-main`), `src-tauri/src/main.rs`
- Test: `scripts/wallpaperPlayer.test.ts`

**Interfaces:**
- Produces (TypeScript):
  ```ts
  // src/wallpaper/types.ts: espejo de WallpaperEntry de la Tarea 2 (campos en camelCase por serde)
  export type WallpaperKind = "web" | "video" | "gif" | "picture" | "youtube" | "unsupported";
  export interface WallpaperEntry { id: string; title: string; kind: WallpaperKind;
    fileName: string; thumbnail: string | null; startSeconds: number | null }
  export type Fit = "fill" | "fit" | "stretch";
  export type PlayerPlan =
    | { tag: "video"; src: string; fit: Fit; start: number; muted: boolean; volume: number }
    | { tag: "img"; src: string; fit: Fit }
    | { tag: "iframe"; src: string };
  export function playerPlan(entry: WallpaperEntry, opts: { fit: Fit; volume: number; streamUrl?: string }): PlayerPlan | null
  export function objectFit(fit: Fit): "cover" | "contain" | "fill"
  ```
  La página expone `window.__elisio.deliver(msg)`: `{t:"load", plan}`, `{t:"pause", paused}`, `{t:"volume", value}`, `{t:"fit", value}`, y los mensajes de datos (`prop`, `audio`, `track`, `system`, `mouse`) que reenvía al `iframe` con `postMessage`. El `playerPlan` de un `Unsupported` devuelve `null`.
- Produces (Rust, `wallpaper.rs`):
  ```rust
  pub fn push(app: &AppHandle, msg: &serde_json::Value)  // eval en la ventana `wallpaper`; no hace nada si no existe
  pub struct WallpaperStatus { pub current: Option<String>, pub paused: bool, pub state: String, pub message: Option<String> } // state: "idle" | "ok" | "error"
  // comandos: wallpaper_start(id), wallpaper_stop(), wallpaper_set_paused(paused), wallpaper_status()
  ```
  `wallpaper_start` crea y engancha la ventana (Tarea 1), manda `load`, luego las propiedades guardadas una por una. `wallpaper_stop` destruye la ventana. Reemplaza al comando de prueba `wallpaper_probe_attach`.

- [ ] **Step 1: Pruebas:** `playerPlan` de un video con `fit: "fill"` → `tag: "video"`, `src` termina en `/<id>/<archivo>` codificado con `encodeURIComponent` por segmento; un `Web` → `iframe`; un `Gif`/`Picture` → `img`; un `Youtube` sin `streamUrl` → `null`, con él → `video` con `start` igual a `start_seconds`; `volume 0` → `muted: true`. `objectFit`: `fill`→`cover`, `fit`→`contain`, `stretch`→`fill`.
- [ ] **Step 2: Correr** `bun test scripts/wallpaperPlayer.test.ts`, ver fallar. **Step 3: Implementar. Step 4: pasar.**
- [ ] **Step 5: Verificar con capturas** uno de cada tipo de la biblioteca de Julián: un video H.264 (Goku), un fondo web (Rain), y comprobar que la ventana no recibe foco ni aparece en la barra de tareas (`Get-Process`/captura).

---

### Task 6: Video HEVC y códecs: convertir a H.264 al importar

**Files:**
- Create: `src-tauri/src/wallpaper_codec.rs`
- Modify: `src-tauri/src/wallpaper_library.rs` (llamar a la conversión al importar y al agregar archivo), `src-tauri/src/main.rs`
- Test: `wallpaper_codec.rs`

**Interfaces:**
- Produces:
  ```rust
  pub fn needs_transcode(codec: &str) -> bool          // "hevc" | "h265" | "mpeg2video" | "wmv3" | desconocido -> true; "h264" | "vp8" | "vp9" | "av1" -> false
  pub fn ffmpeg_args(input: &Path, output: &Path, height_cap: u32) -> Vec<String> // -c:v libx264 -crf 18 -preset medium -pix_fmt yuv420p -movflags +faststart, copia audio, tope de altura
  pub fn find_tool(name: &str) -> Option<PathBuf>       // PATH, carpeta de winget de yt-dlp.FFmpeg, o %LOCALAPPDATA%\Elisio\herramientas
  pub fn probe_codec(file: &Path) -> Result<String, String>   // ffprobe -select_streams v:0 -show_entries stream=codec_name
  // evento a la interfaz: "wallpaper-convert-progress" { id, percent }
  ```
- [ ] **Step 1: Pruebas:** `needs_transcode("hevc") == true`, `("h264") == false`, `("")` y `("zzz")` → `true`; `ffmpeg_args` contiene `-pix_fmt yuv420p`, termina en el archivo de salida y el input va tras `-i`; con `height_cap 2160` incluye un filtro `scale=-2:'min(2160,ih)'`. Con un `.mp4` sin ffprobe disponible `probe_codec` da `Err` (no entra en pánico).
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar** (la conversión corre en un hilo; el fondo aparece en la lista como «convirtiendo…» con porcentaje y se pone solo al terminar; si no hay ffmpeg, se descarga de la misma forma que yt-dlp en la Tarea 7 o se avisa y el fondo se guarda sin convertir). **Step 4: pasar.**
- [ ] **Step 5: Verificar con el video real de Appa (HEVC 4K 60):** se importa, queda H.264 (`ffprobe` lo confirma), se reproduce de fondo y el consumo de procesador de `msedgewebview2.exe` no pasa del 25 % medido 10 s con `Get-Counter`.

---

### Task 7: YouTube con yt-dlp

**Files:**
- Create: `src-tauri/src/wallpaper_youtube.rs`
- Modify: `src-tauri/Cargo.toml` (`sha2`), `src-tauri/src/main.rs`
- Test: `wallpaper_youtube.rs`

**Interfaces:**
- Consumes: `find_tool` (Tarea 6), `push` (Tarea 5).
- Produces:
  ```rust
  pub fn ytdlp_args(url: &str) -> Vec<String>     // -g -f "bv*[vcodec^=avc1][height<=1080]/bv*[height<=1080]" --no-playlist --no-warnings
  pub fn stream_expiry(direct_url: &str) -> Option<u64>   // parámetro `expire=` (segundos Unix) del enlace directo
  pub fn needs_refresh(expiry: Option<u64>, now: u64) -> bool   // true si falta menos de 10 min o no se sabe
  pub fn resolve(url: &str) -> Result<String, String>      // busca yt-dlp, descarga si falta, pide el enlace
  pub fn ensure_ytdlp() -> Result<PathBuf, String>         // PATH -> herramientas\ -> descarga con curl.exe de los lanzamientos oficiales + verificación SHA-256 de SHA2-256SUMS
  ```
  Se pide solo el video (sin audio): en v1 el fondo de YouTube va **sin sonido**. El audio queda para una segunda versión (decisión de Claude: los formatos con audio y buena calidad ya no vienen juntos en YouTube).
- [ ] **Step 1: Pruebas:** `ytdlp_args` incluye `-g` y la URL va al final; `stream_expiry("https://x/videoplayback?expire=1800000000&a=b") == Some(1800000000)` y sin el parámetro `None`; `needs_refresh(Some(now+599), now)` es `true`, `(Some(now+601), now)` es `false`, `(None, now)` `true`; `ensure_ytdlp` con un SHA-256 que no coincide devuelve `Err` y borra el archivo bajado (probado con una función `verify(bytes, sums_text, name)` pura).
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar.** `wallpaper_start` de un fondo `Youtube` resuelve el enlace en un hilo, manda `load` con `streamUrl`, programa un refresco cuando `needs_refresh`, y si el video falla (evento `error` del `<video>`), la página avisa con `fetch("http://fondo.localhost/__report?kind=stream-error")`: el protocolo de la Tarea 4 enruta `__report` a este módulo, que vuelve a resolver el enlace y manda un nuevo `load` (la ventana no tiene IPC, pero sí puede pedir a su propio protocolo). Sin internet: estado `error` con mensaje y el último cuadro sigue.
- [ ] **Step 4: pasar.** **Step 5: Verificar** con el enlace real de Naruto (`t=582`): empieza en el minuto 9:42 (captura), y con la red apagada 30 s el fondo no se cierra.

---

### Task 8: Datos del sistema para fondos web (audio, canción, CPU/RAM/red)

**Files:**
- Create: `src-tauri/src/wallpaper_feed.rs`
- Modify: `src-tauri/src/main.rs`
- Test: `wallpaper_feed.rs`

**Interfaces:**
- Consumes: `push`; `MediaInfo` (`src-tauri/src/types.rs`) para la canción. CPU, RAM y red: reutilizar lo que ya lee el panel «Sistema» de `services.rs` si se puede llamar sin la interfaz; si no, lectura propia con `GetSystemTimes`, `GlobalMemoryStatusEx` y `GetIfTable2` (las features de `windows` ya están en `Cargo.toml`).
- Produces:
  ```rust
  pub struct ApiUsage { pub audio: bool, pub track: bool, pub system: bool }
  pub fn detect_api_usage(dir: &Path) -> ApiUsage   // busca livelyAudioListener / livelyCurrentTrack / livelySystemInformation en .js y .html
  pub fn spectrum_bands(samples: &[f32], bands: usize) -> Vec<f32>   // FFT (rustfft), valores 0.0–1.0, `bands` elementos
  pub fn track_json(info: &MediaInfo) -> serde_json::Value
  pub fn system_json(cpu: f32, ram_used: u64, ram_total: u64, net_down: u64, net_up: u64) -> serde_json::Value
  pub fn start_feeds(app: &AppHandle, usage: ApiUsage) -> FeedGuard   // arranca solo los hilos que hacen falta; al soltar el guard se detienen
  ```
  Captura: loopback del dispositivo de salida (misma técnica que `setup_audio_visualization`), en hilo propio, ~30 envíos por segundo. El tamaño del arreglo y los nombres de campo salen de los fondos reales (ver Tarea 4); anotarlos como constantes con comentario.
- [ ] **Step 1: Pruebas:** `detect_api_usage` sobre una carpeta sintética con un `.js` que menciona `livelyAudioListener` → `{audio:true, track:false, system:false}`, sin menciones → todo `false`; `spectrum_bands` de silencio → todo ceros, de un seno de 1 kHz a 48 kHz → el máximo cae en la banda esperada y todos los valores están en `[0,1]`, y una entrada vacía → ceros sin pánico; `track_json` de `has_media: false` produce el JSON «sin canción» que esperan los fondos.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar. Step 4: pasar.**
- [ ] **Step 5: Verificar:** con Music TV activo y música sonando, dos capturas separadas 1 s son distintas; con Simple System activo, el texto de CPU/RAM cambia.

---

### Task 9: Pausa automática

**Files:**
- Create: `src-tauri/src/wallpaper_pause.rs`
- Modify: `src-tauri/src/wallpaper.rs` (arranca el vigilante con el fondo), `src-tauri/src/main.rs`
- Test: `wallpaper_pause.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct PauseFacts { pub covered: bool, pub on_battery: bool, pub pause_on_battery: bool, pub user_paused: bool }
  pub fn should_pause(f: &PauseFacts) -> bool
  pub fn covers_monitor(win: (i32,i32,i32,i32), monitor: (i32,i32,i32,i32), tolerance: i32) -> bool
  pub fn start_watcher(app: &AppHandle) -> WatcherGuard   // cada 1 s calcula `covered` (ventanas visibles, no minimizadas, no cloaked, no de Elisio, que cubren el monitor) y empuja {"t":"pause"} solo cuando cambia
  ```
- [ ] **Step 1: Pruebas:** `should_pause` es `true` si `covered`, o `user_paused`, o `on_battery && pause_on_battery`; `false` si todo es falso; `on_battery` sin `pause_on_battery` no pausa. `covers_monitor` con una ventana igual al monitor → `true`; con la barra de tareas de 48 px descontada y tolerancia 60 → `true`; ventana de la mitad → `false`.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar** (reutiliza `utils::is_window_fullscreen` y `IsZoomed`; excluye las ventanas `main`, `dock`, `overlay`, `settings` y `wallpaper` de Elisio). **Step 4: pasar.**
- [ ] **Step 5: Verificar:** con Rain activo, abrir una ventana maximizada y comprobar con `Get-Counter` que `msedgewebview2` baja a casi 0 % de procesador en 3 s, y que vuelve al minimizarla.

---

### Task 10: Ratón hacia los fondos interactivos

**Files:**
- Create: `src-tauri/src/wallpaper_input.rs`
- Modify: `src-tauri/src/wallpaper.rs`
- Test: `wallpaper_input.rs`

**Interfaces:**
- Produces:
  ```rust
  pub fn to_css_point(px: (i32, i32), monitor_origin: (i32, i32), scale: f64) -> (f64, f64)
  pub fn is_desktop_class(class_name: &str) -> bool   // "Progman", "WorkerW", "SHELLDLL_DefView", "SysListView32"
  pub struct MouseSample { pub x: f64, pub y: f64, pub left_down: bool }
  pub fn mouse_events(prev: &MouseSample, now: &MouseSample) -> Vec<&'static str>  // "mousemove", "mousedown", "mouseup", "click"
  pub fn start_input(app: &AppHandle) -> InputGuard   // ~60 Hz con GetCursorPos y GetAsyncKeyState(VK_LBUTTON); empuja {"t":"mouse",...} si la ventana bajo el cursor es de escritorio
  ```
- [ ] **Step 1: Pruebas:** `to_css_point((1920,540),(0,0),1.25) == (1536.0, 432.0)`; con monitor en `(-1920,0)` y px `(-960,100)` da `(768.0, 80.0)` a 1.25; `is_desktop_class("SysListView32")` es `true`, `"Chrome_WidgetWin_1"` es `false`; `mouse_events` sin cambios → vacío; cursor movido → `["mousemove"]`; botón pasa de arriba a abajo → `["mousedown"]`; de abajo a arriba → `["mouseup","click"]`.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar. Step 4: pasar.**
- [ ] **Step 5: Verificar con capturas** (sin mover el ratón de Julián: el cursor lo mueve un `SetCursorPos` de la prueba con permiso de Julián, o se deja a Julián hacerlo): Fluids reacciona al ratón sobre el escritorio vacío; con una ventana encima no reacciona.

---

### Task 11: Pestaña «Fondos» en el notch

**Files:**
- Create: `src/panels/WallpaperPanel.tsx`, `src/panels/wallpaperPanel.css`
- Modify: `src/panels/NotchTabs.tsx` (`TabId` + `"wallpapers"`, icono `Image` de lucide, `notch.tabs.wallpapers`), `src/App.tsx` (lista de pestañas ~línea 3340, `panelAvailable`, render ~línea 4239), `src/i18n/locales/en.json`, `es.json`
- Test: `scripts/wallpaperPanel.test.ts` (solo funciones puras)

**Interfaces:**
- Consumes: comandos de las Tareas 2, 3, 5.
- Produces: `export function WallpaperPanel(): JSX.Element` y, en el mismo archivo `src/panels/wallpaperPanelState.ts` (puro): `export function sortEntries(entries: WallpaperEntry[], current: string | null): WallpaperEntry[]` (el activo primero, luego por título sin tildes ni mayúsculas) y `export function addMenuOptions(hasLively: boolean): ("file"|"youtube"|"lively")[]`.
  La interfaz: cuadrícula con miniatura (por `fondo://`), el activo marcado; botón «+» con archivo (diálogo), enlace de YouTube (campo) e «Importar de Lively»; pausa/silencio; clic en un fondo lo pone; clic derecho o botón: propiedades (controles según `PropKind`) y quitar; mensaje de error de `wallpaper_status`.
- [ ] **Step 1: Pruebas:** `sortEntries` deja el activo primero y ordena «Árbol» antes de «Zorro» aunque venga en minúscula; `addMenuOptions(false)` no incluye `"lively"`.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar. Step 4: pasar.** `bun run i18n:check` y `bunx tsc --noEmit` sin errores.
- [ ] **Step 5: Verificar con capturas** (de la parte superior de la pantalla, sin tocar el cursor): la pestaña aparece, la cuadrícula muestra las 18 miniaturas.

---

### Task 12: Sección «Fondos» en Ajustes y arranque con Elisio

**Files:**
- Create: `src/settings/WallpaperTab.tsx` (o sección dentro de `NotchTab.tsx` si la barra lateral de Ajustes ya está llena; ver `src/Settings.tsx`)
- Modify: `src/settings/useSettings.ts` (las 5 claves de Global Constraints, con `useSettingsSync`), `src/Settings.tsx`, `src/App.tsx` (al quedar listo el notch: si `bloom-wallpaper-autostart !== "false"` y `bloom-wallpaper-current` no está vacío, `invoke("wallpaper_start", { id })`), locales `en.json` y `es.json`
- Test: `scripts/wallpaperSettings.test.ts` (puro)

**Interfaces:**
- Produces: `export function shouldAutostart(autostart: string | null, current: string | null, exists: (id: string) => boolean): string | null` en `src/settings/wallpaperSettings.ts` (devuelve el id a poner, o `null`).
- [ ] **Step 1: Pruebas:** `shouldAutostart("true", "abc", () => true) === "abc"`; con `autostart "false"` → `null`; con `current` vacío o `null` → `null`; si el fondo ya no existe (`exists` falso) → `null`; `autostart` ausente cuenta como `"true"`.
- [ ] **Step 2: Correr y ver fallar. Step 3: Implementar** (volumen 0–100, ajuste, pausar con batería, interruptor de arranque; los cambios llegan a la ventana con los mensajes `volume`, `fit`). **Step 4: pasar;** `i18n:check` y `tsc` sin errores.
- [ ] **Step 5: Verificar:** cambiar el ajuste, cerrar y abrir Elisio: el fondo vuelve solo; apagar el interruptor: no vuelve.

---

### Task 13: Construcción completa, instalación y revisión con los 18 fondos

**Files:**
- Modify: `NOTICE.md` (créditos: la compatibilidad de la API de fondos web está inspirada en Lively Wallpaper, GPL-3.0, de rocksdanister; no se copió su código), `README.md` (una sección corta, sin capturas con datos de Julián)

- [ ] **Step 1:** `cargo test --manifest-path src-tauri/Cargo.toml` (todas las pruebas, no solo `wallpaper`), `bun test`, `bun run i18n:check`, `bunx tsc --noEmit`: todo en verde.
- [ ] **Step 2:** `bun run tauri build --no-bundle` en segundo plano con registro. Cerrar `Elisio.exe`, copiar `src-tauri\target\release\bloom.exe` sobre `%LOCALAPPDATA%\Elisio\Elisio.exe` y abrirlo.
- [ ] **Step 3: Recorrer los 18 fondos** (12 web, 5 videos, 1 YouTube) poniendo cada uno y tomando una captura del escritorio; anotar en una tabla cuáles se ven, cuáles reaccionan al audio/ratón/propiedades y el procesador medido. Cualquier fondo que no se vea como en Lively es un fallo a corregir antes de entregar.
- [ ] **Step 4:** Probar el cierre limpio (cerrar Elisio desde la bandeja: sin ventana huérfana), el reinicio del Explorador y desconectar la red con el fondo de YouTube.
- [ ] **Step 5:** Actualizar el respaldo: `git add -A && git diff --cached --binary > %LOCALAPPDATA%\Elisio\cambios-sobre-bloom-3.11.0.patch` desde el clon (sin hacer commit). Reportar a Julián la tabla de Step 3 y lo que quedó fuera (audio de YouTube, Unity/Godot, varios monitores).
