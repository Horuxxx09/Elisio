# Mascota de Elisio: el pollito blanco

Fecha: 2026-12-14. Estado: pendiente de aprobación de Julián.

## Para qué

Julián vio en un reel la mascota de Coucou (Mochi) y quiere que Elisio tenga la suya, para que el notch tenga personalidad. Solo quiere la mascota: no quiere ver la actividad de Claude Code, ni aprobar permisos desde el notch, ni nada en el celular.

## Qué se logra

- Un pollito blanco, dibujado con código (SVG), en el estilo «Opción A» de la maqueta que Julián eligió (`%LOCALAPPDATA%\Elisio\mascota-opciones.html`): copete de plumas, alitas, pico y patas naranjas, borde café, cachetes rosados.
- Siempre a la vista. El notch de Julián está en modo «Asomar» y pasa escondido casi todo el tiempo, así que el pollito no puede vivir solo dentro del notch.
- Sigue el cursor con los ojos y parpadea.
- Cambia de pose según lo que pase en el computador y reacciona a los clics.

## Qué no se hace

- No se copia a Mochi ni sus sonidos (son de su autor). El personaje es propio.
- No hace sonidos.
- No usa la pose «Asomándose»: encima del borde de arriba no hay pantalla.
- No se conecta con Claude Code ni con otros agentes.
- No sale del notch a pasear por el escritorio ni se puede arrastrar.

## Lo que sería un fracaso aunque funcione

- Que el pollito le robe clics a lo que hay debajo, fuera de su propio cuadrito.
- Que el notch empiece a bajar o a parpadear por culpa del pollito.
- Que gaste procesador cuando no se ve (pantalla completa, mascota apagada).

## Dónde está y cómo se mueve

| Estado del notch | Dónde está el pollito | Pose base |
|---|---|---|
| Escondido | Cuelga del borde de arriba, 52 px a la izquierda del centro (queda dentro de la huella del notch) | Colgando |
| Abajo, cerrado (píldora) | Dentro de la píldora, a la izquierda | Sentado |
| Abierto (música o un panel) | Fuera, colgando al lado izquierdo del notch | Colgando |
| App en pantalla completa | No se ve (igual que el notch) | — |

Con la mascota encendida, la píldora cerrada crece 34 px por cada lado para que el reloj siga centrado y el pollito tenga su lugar. El paso de una posición a otra se anima.

## Qué hace en cada momento

De mayor a menor prioridad; gana la primera que aplique:

1. **Enojado** (6 s): 5 clics en menos de 4 s. Se infla, frunce el ceño y mira para otro lado. Si se le sigue haciendo clic, el tiempo vuelve a empezar.
2. **Risa** (1,5 s): un clic.
3. **Feliz, salta** (2 s): termina el temporizador, se conecta el cargador o se conecta un dispositivo.
4. **Preocupado** (6 s): la batería baja del umbral de batería baja.
5. **Concentrado**: el temporizador (pomodoro) está corriendo. Escribe en su cuaderno.
6. **Con música**: hay música sonando. Audífonos y mueve la cabeza.
7. **Dormido**: 3 minutos sin mover el mouse. Despierta al moverlo.
8. **Preocupado en reposo**: batería baja y sin cargador.
9. **Normal**: sigue el cursor con los ojos y parpadea. Sentado dentro del notch saluda con el ala.

Hacer clic en el pollito no baja el notch. El notch sigue bajando como hoy, al llevar el cursor al borde de arriba.

Poses a dibujar: colgando, sentado saludando, con música, concentrado, feliz, dormido (ya están en la maqueta), y tres nuevas: risa, enojado y preocupado. Las poses de dentro del notch se dibujan sentadas; fuera del notch, colgando, con la misma cara y accesorios.

## Ajustes

Un interruptor en Ajustes → Notch: «Mascota» (clave `bloom-pet-enabled`, encendido por defecto). Apagado: no se dibuja, no consulta el cursor y la píldora vuelve a su ancho normal.

## Caminos considerados

1. **Dentro de la ventana del notch** (elegido). El pollito es un elemento más de la ventana `main`, como las burbujas que ya salen al lado del notch. Puede pasar de colgar a meterse en la píldora con una sola animación y conoce el estado del notch sin intermediarios. A cambio toca la lógica delicada de clics de esa ventana: hoy es «transparente a los clics» cuando el notch está escondido, y hay que abrirle una excepción solo para el cuadrito del pollito.
2. **Ventana propia para el pollito.** No toca la lógica del notch, pero «meterse dentro» sería un truco de una ventana encima de otra: chocaría con el clima y la carátula que aparecen a la izquierda de la píldora, y habría que sincronizar dos ventanas.
3. **Imágenes pintadas en vez de dibujo con código.** Se verían como las láminas de Julián, pero sin ojos que sigan el cursor ni parpadeo. Descartado cuando Julián eligió la Opción A de la maqueta dibujada.

Julián dejó el «cómo» en manos de Claude; el camino 1 es decisión de Claude.

## Cómo se construye (decisiones de Claude)

- `src/pet/petState.ts`: función pura que decide la pose a partir de las señales (clics recientes, eventos, temporizador, música, batería, inactividad) y del reloj. Con pruebas en `scripts/petState.test.ts` (bun test, como `dockGeometry.test.ts`).
- `src/pet/PetChick.tsx` y `src/pet/pet.css`: el dibujo SVG por piezas (cuerpo, ojos, pico, alas, patas, accesorios) y las animaciones. Parte del código de la maqueta.
- `src/App.tsx`: monta el pollito junto a las burbujas, le pasa las señales que ya existen (`isPlaying`, temporizador, `isCharging`, `batteryLevel`, alertas de dispositivo, `isHidden`, `isOpen`, `isVisible`) y suma su rectángulo a la región de la ventana. Ensancha la píldora cerrada.
- Rust (`commands.rs`, `services.rs`, `state.rs`, `main.rs`):
  - `update_pet_rect`: la ventana le dice al gancho del mouse dónde está el pollito. Dentro de ese rectángulo la ventana deja de ser transparente a los clics, aunque el notch esté escondido. Rectángulo vacío cuando no se ve.
  - `cursor_in_main_window`: posición del cursor relativa a la ventana `main`, para los ojos y para detectar inactividad. El frontend la consulta unas 12 veces por segundo solo mientras el pollito se ve.
- Textos nuevos (interruptor y descripciones) en `en.json` y `es.json`.

## Lo que queda a criterio de quien construye

- El trazo exacto de las tres poses nuevas.
- Duraciones finas de las animaciones.
- El tamaño exacto dentro de la píldora (unos 30 px) y colgando (unos 34 px).
