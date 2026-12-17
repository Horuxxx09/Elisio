# Elisio

Elisio es una versión personalizada de **[Bloom](https://github.com/little-systems/bloom)**, la isla (notch) y dock para el escritorio de Windows creada por **sehaz** y el equipo **little-systems**.

> **Crédito.** Todo el código base de este proyecto es de Bloom y pertenece a sus autores originales. Elisio parte de la versión `v3.11.0` de Bloom y se publica bajo la misma licencia, **GPL-3.0**. Este repositorio conserva el historial de commits original, así que cada línea heredada sigue a nombre de quien la escribió. Si te gusta lo que ves, visita y apoya el proyecto original: https://github.com/little-systems/bloom

## Cómo se ve

<p align="center">
  <img src="docs/capturas/isla-cerrada.png" alt="Isla cerrada con el pollito y la hora" />
  <br />
  <img src="docs/capturas/isla-clima-hora-bateria.png" alt="Isla con clima, hora y batería" />
</p>

<p align="center">
  <img src="docs/capturas/panel-controles.png" alt="Panel de controles: WiFi, Bluetooth, volumen y brillo" width="480" />
  <img src="docs/capturas/panel-tareas.png" alt="Panel de tareas" width="480" />
</p>

<p align="center">
  <img src="docs/capturas/panel-calendario.png" alt="Calendario y temporizador" width="620" />
</p>

### Fondos animados

Fondos de la biblioteca de Lively corriendo en Elisio, detrás de los íconos del escritorio (recortados para no mostrar los íconos): un fondo web con parallax, una medusa, una sala en 3D, un túnel que reacciona al audio, triángulos con luz y la lluvia de código.

<p align="center">
  <img src="docs/capturas/fondos-escritorio.png" alt="Seis fondos animados corriendo detrás del escritorio" />
</p>

Cada fondo trae sus propios controles, que se cambian desde la isla; y en Ajustes > Fondos se elige si arranca con Elisio, el volumen, cómo se ajusta a la pantalla y si se pausa con batería.

<p align="center">
  <img src="docs/capturas/fondos-propiedades.png" alt="Controles de un fondo en la pestaña Fondos de la isla" width="450" />
  <img src="docs/capturas/fondos-ajustes.png" alt="Ajustes de Elisio, pestaña Fondos" width="450" />
</p>

## Qué cambia respecto a Bloom 3.11.0

- **Reproductor compacto**: barra de progreso ondulada, control de volumen siempre visible, insignia de nota en la carátula y letras sincronizadas desde [lrclib.net](https://lrclib.net).
- **Barra de pestañas** en la isla abierta (`src/panels/NotchTabs.tsx`).
- **Paneles nuevos** (`src/panels/`): buscador de aplicaciones, notas, tareas y portapapeles (30 elementos, texto y hasta 12 imágenes; la parte de imágenes está en `src-tauri/src/clipboard_history.rs`).
- **Mascota**: un pollito en SVG que cuelga del borde de la pantalla, vive dentro de la isla, sigue el cursor con los ojos y cambia de ánimo (`src/pet/`). Se activa o desactiva en Ajustes > Notch.
- **Fondos animados** (pestaña «Fondos» de la isla y Ajustes > Fondos): videos, páginas web interactivas, enlaces de YouTube (solo imagen) y fondos importados desde una biblioteca de Lively Wallpaper (copiada una sola vez; Elisio no queda conectado a Lively). Se dibujan con WebView2 detrás de los íconos del escritorio, reciben audio, canción, datos del sistema y ratón con el mismo formato que Lively, y se pausan solos si una ventana tapa la pantalla. Código en `src-tauri/src/wallpaper*.rs` y `src/wallpaper/`. Límites: un solo monitor y sin fondos de Unity/Godot.
- **Nombre y logo propios**: el producto, las ventanas y el menú de la bandeja se llaman Elisio. El logo es un dibujo original de Julián Trujillo.

Por decisión, los nombres internos no se cambiaron (identificador `com.sehaz.bloom`, claves de ajustes con prefijo `bloom-`, paquete de Cargo), para no romper la compatibilidad con el código de origen y facilitar la integración de futuras versiones.

La lista completa de cambios está en el historial de git: el primer commit propio de Elisio viene justo después de `chore(release): v3.11.0`.

## Cómo compilar

Requisitos: Windows 10/11, [Bun](https://bun.sh), [Rust](https://rustup.rs) y las herramientas de compilación de C++ de Visual Studio.

```powershell
bun install --frozen-lockfile
bun run tauri build --no-bundle
```

El ejecutable queda en `src-tauri\target\release\bloom.exe` (se puede renombrar a `Elisio.exe`). La primera compilación tarda unos 15 minutos.

> El actualizador integrado todavía apunta a las versiones oficiales de Bloom. Si lo aceptas, se instalará Bloom sin los cambios de Elisio.

## Licencia

[GPL-3.0](LICENSE), igual que Bloom. Consulta también [NOTICE.md](NOTICE.md). El README original de Bloom se conserva en [README.bloom.md](README.bloom.md).

