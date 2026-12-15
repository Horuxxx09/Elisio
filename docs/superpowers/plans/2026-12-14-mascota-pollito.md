# Mascota de Elisio (pollito blanco): plan de construcción

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un pollito blanco dibujado en SVG que vive en el notch de Elisio, siempre a la vista, sigue el cursor con los ojos y cambia de pose según lo que pasa.

**Architecture:** El pollito es un elemento más de la ventana `main` (la del notch), hermano de las burbujas de actividad. Una función pura decide el ánimo y otra la ubicación; un hook reúne las señales que `App.tsx` ya tiene y consulta el cursor a Rust; Rust abre una excepción de clics solo para el rectángulo del pollito.

**Tech Stack:** React 19 + TypeScript, framer-motion (ya en el proyecto), SVG con animaciones CSS/SMIL, Tauri 2 + Rust (crate `windows` 0.62), pruebas con `bun test`.

**Spec:** `docs/superpowers/specs/2026-12-14-mascota-pollito-design.md`

## Global Constraints

- Sin sonidos. Sin la pose «Asomándose». Sin conexión con Claude Code ni otros agentes.
- Personaje propio: estilo «Opción A» de `%LOCALAPPDATA%\Elisio\mascota-opciones.html`. No se copia arte ni sonidos de Coucou.
- Sin dependencias nuevas (ni npm ni cargo).
- El identificador `com.sehaz.bloom` y el prefijo `bloom-` de las claves no cambian. Clave nueva: `bloom-pet-enabled`, `"true"` por defecto.
- Todo texto visible va por `t()` con entrada en `en.json` y `es.json`.
- Con la mascota apagada o sin verse (pantalla completa): no se dibuja, no consulta el cursor, no deja rectángulo de clics.
- Los tiempos se miden con `performance.now()` (reloj que no retrocede).
- Sin commits: la regla de la sesión es no hacer commits si Julián no los pide. Los cambios se guardan en `%LOCALAPPDATA%\Elisio\cambios-sobre-bloom-3.11.0.patch`.
- `bun` no está en el PATH: añadir `%LOCALAPPDATA%\Microsoft\WinGet\Packages\Oven-sh.Bun_*\bun-windows-x64` y `%USERPROFILE%\.cargo\bin`.

## Review Focus

1. **El pollito roba clics fuera de su cuadrito o cuando no se ve.** Se espera que solo su rectángulo deje de ser transparente a los clics, y ninguno cuando está apagado u oculto. → prueba Rust de `pet_rect_contains` (Tarea 3) y prueba de `petPlacement` que devuelve `null` (Tarea 1).
2. **Pantalla con escala distinta de 100 %.** El rectángulo llega en píxeles CSS y el cursor en físicos; a 150 % debe coincidir. → `pet_rect_contains` con escala 1.5 (Tarea 3).
3. **Varias señales a la vez** (música + temporizador + batería baja + clic). Debe ganar la de mayor prioridad del spec. → prueba de prioridades (Tarea 1).
4. **Clics en el límite.** El 5.º clic justo a los 4000 ms del 1.º no enoja; a los 3999 ms sí; un clic estando enojado reinicia los 6 s. → pruebas de `poke` (Tarea 1).
5. **El computador vuelve de reposo** (salto grande de tiempo). No debe quedar enojado ni feliz para siempre; queda dormido hasta que se mueva el mouse. → prueba con salto de una hora (Tarea 1).

---

### Task 1: Lógica pura del ánimo y la ubicación

**Files:**
- Create: `src/pet/petState.ts`
- Test: `scripts/petState.test.ts`

**Interfaces:**
- Produces:
  ```ts
  export type PetMood = "idle" | "worried" | "sleep" | "music" | "focus" | "happy" | "laugh" | "angry";
  export type PetPosture = "hang" | "sit";
  export const ANGRY_CLICKS = 5, ANGRY_WINDOW_MS = 4000, ANGRY_MS = 6000, LAUGH_MS = 1500,
    HAPPY_MS = 2000, WORRIED_MS = 6000, SLEEP_AFTER_MS = 180000, PET_SIZE = 34, PET_SLOT = 34;
  export interface PokeState { clicks: number[]; angryUntil: number; laughUntil: number }
  export const NO_POKES: PokeState;                       // { clicks: [], angryUntil: 0, laughUntil: 0 }
  export function poke(state: PokeState, now: number): PokeState;
  export interface PetSignals { now: number; pokes: PokeState; happyAt: number | null; worriedAt: number | null;
    timerRunning: boolean; musicPlaying: boolean; lastMoveAt: number; batteryLow: boolean }
  export function petMood(s: PetSignals): PetMood;
  export interface PetPlacementInput { enabled: boolean; notchVisible: boolean; notchHidden: boolean; inside: boolean; pillWidth: number }
  /** left = píxeles desde el centro de la pantalla hasta el borde izquierdo del pollito. null = no se dibuja. */
  export function petPlacement(p: PetPlacementInput): { posture: PetPosture; left: number } | null;
  ```

- [ ] **Step 1: Escribir las pruebas que fallan** en `scripts/petState.test.ts` (formato de `scripts/dockGeometry.test.ts`):

```ts
import { expect, test } from "bun:test";
import { NO_POKES, petMood, petPlacement, poke, type PetSignals } from "../src/pet/petState";

const base: PetSignals = { now: 10_000, pokes: NO_POKES, happyAt: null, worriedAt: null,
	timerRunning: false, musicPlaying: false, lastMoveAt: 10_000, batteryLow: false };
const pokes = (...at: number[]) => at.reduce(poke, NO_POKES);

test("un clic hace reír 1,5 s", () => {
	const p = poke(NO_POKES, 1000);
	expect(petMood({ ...base, now: 1000, lastMoveAt: 1000, pokes: p })).toBe("laugh");
	expect(petMood({ ...base, now: 2499, lastMoveAt: 2499, pokes: p })).toBe("laugh");
	expect(petMood({ ...base, now: 2500, lastMoveAt: 2500, pokes: p })).toBe("idle");
});

test("5 clics en menos de 4 s enojan 6 s; en el límite no", () => {
	const fast = pokes(0, 1000, 2000, 3000, 3999);
	expect(petMood({ ...base, now: 3999, lastMoveAt: 3999, pokes: fast })).toBe("angry");
	expect(petMood({ ...base, now: 9998, lastMoveAt: 9998, pokes: fast })).toBe("angry");
	expect(petMood({ ...base, now: 9999, lastMoveAt: 9999, pokes: fast })).toBe("idle");
	const slow = pokes(0, 1000, 2000, 3000, 4000);
	expect(petMood({ ...base, now: 4000, lastMoveAt: 4000, pokes: slow })).toBe("laugh");
});

test("un clic estando enojado reinicia los 6 s y no hace reír", () => {
	const again = poke(pokes(0, 500, 1000, 1500, 2000), 7000);
	expect(petMood({ ...base, now: 12_999, lastMoveAt: 12_999, pokes: again })).toBe("angry");
	expect(petMood({ ...base, now: 13_000, lastMoveAt: 13_000, pokes: again })).toBe("idle");
});

test("prioridades cuando coinciden varias señales", () => {
	const busy = { ...base, timerRunning: true, musicPlaying: true, batteryLow: true };
	expect(petMood({ ...busy, happyAt: 9000, worriedAt: 9000 })).toBe("happy");
	expect(petMood({ ...busy, worriedAt: 9000 })).toBe("worried");
	expect(petMood(busy)).toBe("focus");
	expect(petMood({ ...busy, timerRunning: false })).toBe("music");
	expect(petMood({ ...base, batteryLow: true })).toBe("worried");
	expect(petMood({ ...base, batteryLow: true, lastMoveAt: 10_000 - 180_000 })).toBe("sleep");
	expect(petMood({ ...busy, pokes: poke(NO_POKES, 9500), happyAt: 9900 })).toBe("laugh");
});

test("se duerme a los 3 minutos sin mover el mouse y despierta al moverlo", () => {
	expect(petMood({ ...base, now: 189_999, lastMoveAt: 10_000 })).toBe("idle");
	expect(petMood({ ...base, now: 190_000, lastMoveAt: 10_000 })).toBe("sleep");
	expect(petMood({ ...base, now: 190_050, lastMoveAt: 190_050 })).toBe("idle");
});

test("al volver de reposo no queda enojado ni feliz", () => {
	const angry = pokes(0, 100, 200, 300, 400);
	expect(petMood({ ...base, now: 3_600_000, lastMoveAt: 400, pokes: angry, happyAt: 300 })).toBe("sleep");
});

test("ubicación según el estado del notch", () => {
	const on = { enabled: true, notchVisible: true, notchHidden: false, inside: true, pillWidth: 208 };
	expect(petPlacement({ ...on, enabled: false })).toBeNull();
	expect(petPlacement({ ...on, notchVisible: false })).toBeNull();
	expect(petPlacement({ ...on, notchHidden: true })).toEqual({ posture: "hang", left: -69 });
	expect(petPlacement(on)).toEqual({ posture: "sit", left: -98 });
	expect(petPlacement({ ...on, inside: false, pillWidth: 360 })).toEqual({ posture: "hang", left: -222 });
});
```

- [ ] **Step 2: Correr y ver que falla.** `bun test scripts/petState.test.ts` → falla porque no existe `src/pet/petState.ts`.

- [ ] **Step 3: Implementar `src/pet/petState.ts`** con las firmas de arriba.
  - `poke`: si `now < angryUntil`, devuelve `{ clicks: [], angryUntil: now + ANGRY_MS, laughUntil: 0 }`. Si no, conserva los clics con `now - t < ANGRY_WINDOW_MS` y añade `now`; con `ANGRY_CLICKS` o más queda enojado (clics vacíos, sin risa); si no, `laughUntil = now + LAUGH_MS`.
  - `petMood`, en este orden: `angry` (`now < angryUntil`), `laugh` (`now < laughUntil`), `happy` (`now - happyAt < HAPPY_MS`), `worried` (`now - worriedAt < WORRIED_MS`), `focus`, `music`, `sleep` (`now - lastMoveAt >= SLEEP_AFTER_MS`), `worried` (`batteryLow`), `idle`.
  - `petPlacement`: `null` si `!enabled || !notchVisible`. Escondido: `hang`, `left = -52 - PET_SIZE / 2`. Dentro: `sit`, `left = -pillWidth / 2 + 6`. Fuera: `hang`, `left = -pillWidth / 2 - 8 - PET_SIZE`.

- [ ] **Step 4: Correr y ver que pasa.** `bun test scripts/petState.test.ts` → 7 pass, 0 fail.

### Task 2: El dibujo del pollito

**Files:**
- Create: `src/pet/chickArt.ts`, `src/pet/PetChick.tsx`, `src/pet/pet.css`
- Test: `scripts/chickArt.test.ts`

**Interfaces:**
- Consumes: `PetMood`, `PetPosture`, `PET_SIZE` de la Tarea 1.
- Produces:
  ```ts
  // chickArt.ts — marcado SVG como texto, sin React
  export function chickSvg(mood: PetMood, posture: PetPosture): string;
  // PetChick.tsx
  export function PetChick(props: { mood: PetMood; posture: PetPosture; left: number;
    look: { x: number; y: number } | null; onPoke: () => void }): JSX.Element;
  ```
  El elemento raíz de `PetChick` lleva la clase `pet-chick` (la usa la Tarea 4 para la región de la ventana).

- [ ] **Step 1: Escribir la prueba que falla** en `scripts/chickArt.test.ts`:

```ts
import { expect, test } from "bun:test";
import { chickSvg } from "../src/pet/chickArt";

const MOODS = ["idle", "worried", "sleep", "music", "focus", "happy", "laugh", "angry"] as const;

test("cada ánimo y postura produce un SVG completo y distinto", () => {
	const seen = new Set<string>();
	for (const mood of MOODS) for (const posture of ["hang", "sit"] as const) {
		const svg = chickSvg(mood, posture);
		expect(svg.startsWith("<svg")).toBe(true);
		expect(svg.endsWith("</svg>")).toBe(true);
		expect(svg).not.toContain("undefined");
		expect(svg).not.toContain("NaN");
		seen.add(svg.replace(/id="[^"]+"|url\(#[^)]+\)/g, ""));
	}
	expect(seen.size).toBe(16);
});

test("solo los ánimos despiertos y tranquilos siguen el cursor", () => {
	for (const mood of ["idle", "music", "worried"] as const) expect(chickSvg(mood, "hang")).toContain('class="look"');
	for (const mood of ["sleep", "happy", "laugh", "angry", "focus"] as const) expect(chickSvg(mood, "sit")).not.toContain('class="look"');
});
```

- [ ] **Step 2: Correr y ver que falla.** `bun test scripts/chickArt.test.ts` → falla porque no existe `chickArt.ts`.

- [ ] **Step 3: Implementar `chickSvg`** partiendo de la función `chick('A', pose)` de `%LOCALAPPDATA%\Elisio\mascota-opciones.html` (mismas piezas, colores y `viewBox="-10 -24 120 124"`), quitando la variante B y la pose `peek`. Postura `hang`: brazos arriba agarrados y balanceo (como la pose `hang` de la maqueta, sin dibujar la barra negra). Postura `sit`: sentado con patas. Cara y accesorios por ánimo:
  - `idle`: ojos abiertos (grupo `class="look"` con parpadeo); sentado saluda con el ala derecha.
  - `music`: audífonos rosados, cabeceo, ojos abiertos con `look`.
  - `focus`: audífonos no; cuaderno y lápiz, ojos hacia abajo.
  - `happy`: ojos `^ ^`, pico abierto, salto y destellos.
  - `sleep`: ojos cerrados, `z Z` flotando, respiración. Colgando: duerme agarrado, sin balanceo.
  - `laugh` (nueva): ojos `> <`, pico abierto, temblor rápido de risa, cachetes más marcados.
  - `angry` (nueva): cejas inclinadas, ojos entrecerrados mirando a un lado, cuerpo un 6 % más ancho (inflado), cachetes rojos, marca de enojo.
  - `worried` (nueva): cejas caídas, pico pequeño en línea, gota de sudor; ojos con `look`.

- [ ] **Step 4: Correr y ver que pasa.** `bun test scripts/chickArt.test.ts` → 2 pass.

- [ ] **Step 5: Implementar `PetChick.tsx` y `pet.css`.** `motion.div.pet-chick` con `position: fixed; top: 0; left: 50%`, ancho `PET_SIZE`, `x` animado hacia `left` con resorte, y el SVG puesto con `dangerouslySetInnerHTML` (memoizado por `mood` + `posture`). `onClick` llama `onPoke` y corta la propagación (para no abrir el notch). Un efecto aplica `look` como `transform` al grupo `.look`. `aria-label` con `t("notch.pet.label")`. Las animaciones de la maqueta (`blink`, `jump`, `tw`, `z`, `breathe`, `bob`) van a `pet.css` con prefijo `pet-`.

- [ ] **Step 6: Revisar el dibujo a la vista.** Generar `scratchpad/mascota/galeria.html` con las 16 combinaciones (script de bun que importa `chickSvg` y `pet.css`) y capturarla con Playwright + Edge sin ventana. Esperado: las 8 caras se distinguen a 34 px y ninguna pieza queda cortada.

### Task 3: Rust — rectángulo del pollito y posición del cursor

**Files:**
- Modify: `src-tauri/src/state.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/services.rs`, `src-tauri/src/main.rs`

**Interfaces:**
- Produces (comandos Tauri, registrados en `generate_handler!`):
  - `update_pet_rect(rect: Option<IntRect>)`: rectángulo del pollito en píxeles CSS de la ventana `main`; `None` cuando no se ve.
  - `pet_cursor() -> Option<[i32; 2]>`: cursor en píxeles físicos relativo a la esquina de la ventana `main`; `None` si no se conoce la ventana.
- Produces (interno): `pub static PET_RECT: Mutex<Option<IntRect>>` en `state.rs`; `fn pet_rect_contains(win_x: i32, win_y: i32, rect: &IntRect, scale: f64, cursor_x: i32, cursor_y: i32) -> bool` en `services.rs`.

- [ ] **Step 1: Escribir la prueba que falla** en el `mod tests` de `services.rs`:

```rust
#[test]
fn pet_rect_contains_scales_css_rect_to_physical_pixels() {
    let rect = IntRect { x: 891, y: 0, width: 34, height: 40 };
    assert!(pet_rect_contains(0, 0, &rect, 1.0, 891, 0));
    assert!(pet_rect_contains(0, 0, &rect, 1.0, 924, 39));
    assert!(!pet_rect_contains(0, 0, &rect, 1.0, 925, 10));
    assert!(!pet_rect_contains(0, 0, &rect, 1.0, 900, 41));
    // 150 %: the same CSS rect covers 1336..1387 x 0..60 physical pixels.
    assert!(pet_rect_contains(0, 0, &rect, 1.5, 1337, 59));
    assert!(!pet_rect_contains(0, 0, &rect, 1.5, 1335, 10));
    // A window that does not start at the origin (second monitor).
    assert!(pet_rect_contains(1920, 0, &rect, 1.0, 1920 + 900, 5));
}
```

- [ ] **Step 2: Implementar.** `PET_RECT` en `state.rs`. `update_pet_rect` y `pet_cursor` en `commands.rs` (`pet_cursor` usa `GetCursorPos` y `MAIN_WINDOW_RECT`). En la función de `services.rs` que calcula `is_click_interactive` (la que define `let scale = crate::state::webview_scale("main", monitor_scale)`), justo antes de `let final_ignore = !is_click_interactive;`: si hay `PET_RECT` y `pet_rect_contains(...)`, `is_click_interactive = true`, sin depender de `NOTCH_IS_VISIBLE`. Registrar los dos comandos en `main.rs`.

- [ ] **Step 3: Correr la prueba.** En `src-tauri`: `cargo test --locked pet_rect_contains` → 1 passed. (La primera vez compila el perfil de pruebas completo, unos 15 minutos: correrla de fondo mientras se hace la Tarea 4.)

### Task 4: Conectar el pollito al notch

**Files:**
- Create: `src/pet/usePet.ts`
- Modify: `src/App.tsx`, `src/App.css`

**Interfaces:**
- Consumes: Tareas 1, 2 y 3.
- Produces:
  ```ts
  export function usePet(input: { enabled: boolean; notchVisible: boolean; notchHidden: boolean; inside: boolean;
    pillWidth: number; musicPlaying: boolean; timerRunning: boolean; timerFinished: boolean; charging: boolean;
    batteryLevel: number; lowBatteryThreshold: number; deviceConnectedKey: string | null }):
    { placement: { posture: PetPosture; left: number } | null; mood: PetMood; look: { x: number; y: number } | null; onPoke: () => void };
  ```

- [ ] **Step 1: Implementar `usePet`.** Guarda `PokeState`, `happyAt`, `worriedAt` y `lastMoveAt` en refs con `performance.now()`. Eventos: `timerFinished` pasa a `true`, `charging` pasa a `true` o cambia `deviceConnectedKey` a un valor no nulo → `happyAt`; `batteryLevel` cruza hacia abajo `lowBatteryThreshold` sin cargador → `worriedAt`. Mientras `placement !== null`: consulta `pet_cursor` cada 80 ms (cada 500 ms si duerme), actualiza `lastMoveAt` cuando cambia, calcula `look` desde el centro del elemento `.pet-chick` (máximo 3,4 px en x y 2,8 en y, como la maqueta) y recalcula el ánimo; solo cambia estado de React cuando el ánimo o `look` cambian. Con `placement === null` no hay intervalos.

- [ ] **Step 2: Montar en `App.tsx`.**
  - Ajuste `settingsPetEnabled` leído de `bloom-pet-enabled` (por defecto `true`) en los tres sitios donde se lee `bloom-notch-system-enabled`.
  - `petInside = !isHidden && !isOpen && !agentAlert && !agentAlertOnScreen && !deviceAlertOnScreen && bloomMode !== "announcement" && bloomMode !== "device" && bloomMode !== "shelf"`.
  - `getDynamicWidth` suma `PET_SLOT * 2` cuando `settingsPetEnabled && petInside`; la fila `.main-row` recibe 34 px de relleno a cada lado en ese caso (clase `has-pet`, en `App.css`).
  - `<PetChick>` se dibuja solo en la ventana `main`, junto a las burbujas, con lo que devuelve `usePet`.
  - En `updateNotchRegion`, añadir `[".pet-chick", 14]` a `measureElements`.
  - Un efecto envía `update_pet_rect` con el rectángulo del elemento (o `null`) cuando cambia `placement`, y `null` al desmontar.

- [ ] **Step 3: Verificar tipos.** `bun run build` → termina sin errores de TypeScript.

### Task 5: Interruptor en Ajustes

**Files:**
- Modify: `src/settings/useSettings.ts`, `src/settings/NotchTab.tsx`, `src/Settings.tsx`, `src/i18n/locales/en.json`, `src/i18n/locales/es.json`, `SETTINGS.md`

- [ ] **Step 1: Añadir el ajuste** siguiendo el patrón de `systemPanelEnabled` (estado, lectura, mapa de sincronización, `togglePet` que guarda `bloom-pet-enabled`), con valor inicial `true`. Fila nueva en la pestaña Notch con `SettingRow`.
- [ ] **Step 2: Textos.** `settings.notch.pet`: "Mascot" / "Mascota". `settings.notch.petDesc`: "A little chick that lives in the notch and follows your cursor" / "Un pollito que vive en el notch y sigue tu cursor". `notch.pet.label`: "Mascot" / "Mascota". Fila en `SETTINGS.md`.
- [ ] **Step 3: Verificar.** `bun run i18n:check` → "Translation check passed". `bun run i18n:reference`. `bun run build` → sin errores.

### Task 6: Compilar, instalar y revisar con Julián

- [ ] **Step 1:** `bun test scripts/petState.test.ts scripts/chickArt.test.ts` → todo pasa.
- [ ] **Step 2:** `bun run tauri build --no-bundle` de fondo con salida a un registro → "Built application at".
- [ ] **Step 3:** Cerrar `Elisio.exe`, copiar `src-tauri\target\release\bloom.exe` sobre `%LOCALAPPDATA%\Elisio\Elisio.exe` y abrirlo.
- [ ] **Step 4:** Julián revisa a la vista (no mover su cursor): cuelga con el notch escondido, se mete al bajar el notch, sigue el cursor, un clic lo hace reír, cinco lo enojan, y los clics al lado del pollito llegan a la ventana de abajo.
- [ ] **Step 5:** Regenerar `%LOCALAPPDATA%\Elisio\cambios-sobre-bloom-3.11.0.patch` y actualizar la memoria de Elisio.
