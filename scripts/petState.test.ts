import { expect, test } from "bun:test";
import { NO_POKES, petMood, petPlacement, poke, type PetSignals , petBox, petLook, petEvent, petClickBox, type PetFacts } from "../src/pet/petState";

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
	expect(petPlacement({ ...on, notchHidden: true })).toEqual({ posture: "hang", left: -74 });
	expect(petPlacement(on)).toEqual({ posture: "sit", left: -102 });
	expect(petPlacement({ ...on, inside: false, pillWidth: 360 })).toEqual({ posture: "hang", left: -232 });
});

test("petBox da el cuadro del pollito en píxeles de la ventana, con el zoom de Elisio", () => {
	// 1920 de ancho, sin zoom: 69 px a la izquierda del centro.
	expect(petBox(1920, 1, -69)).toEqual({ x: 891, y: 0, width: 44, height: 42 });
	// Con zoom 1,25 todo crece desde el centro de la pantalla.
	expect(petBox(1920, 1.25, -100)).toEqual({ x: 835, y: 0, width: 55, height: 52.5 });
});

test("petLook mira hacia el cursor sin pasarse de los ojos", () => {
	const box = { x: 891, y: 0, width: 34, height: 36 };
	// Cursor justo en el centro del pollito: mira al frente.
	expect(petLook(box, 908, 18)).toEqual({ x: 0, y: 0 });
	// Muy lejos a la derecha y abajo: llega al tope (3,4 y 2,8).
	const far = petLook(box, 3000, 2000);
	expect(far.x).toBeCloseTo(3.4 * Math.cos(Math.atan2(1982, 2092)), 5);
	expect(far.y).toBeCloseTo(2.8 * Math.sin(Math.atan2(1982, 2092)), 5);
	// A la izquierda, a la misma altura.
	expect(petLook(box, 0, 18)).toEqual({ x: -3.4, y: 0 });
	// Cerca: se mueve menos que el tope.
	expect(Math.abs(petLook(box, 918, 18).x)).toBeLessThan(3.4);
});

test("petEvent reconoce lo que alegra o preocupa al pollito", () => {
	const calm: PetFacts = { timerFinished: false, charging: false, deviceConnectedKey: null,
		batteryLevel: 80, lowBatteryThreshold: 20 };
	// La primera lectura no es un suceso.
	expect(petEvent(null, { ...calm, charging: true })).toBe(null);
	expect(petEvent(calm, calm)).toBe(null);
	expect(petEvent(calm, { ...calm, timerFinished: true })).toBe("happy");
	expect(petEvent(calm, { ...calm, charging: true })).toBe("happy");
	expect(petEvent({ ...calm, charging: true }, calm)).toBe(null);
	expect(petEvent(calm, { ...calm, deviceConnectedKey: "a" })).toBe("happy");
	expect(petEvent({ ...calm, deviceConnectedKey: "a" }, { ...calm, deviceConnectedKey: "a" })).toBe(null);
	expect(petEvent({ ...calm, deviceConnectedKey: "a" }, calm)).toBe(null);
	expect(petEvent({ ...calm, deviceConnectedKey: "a" }, { ...calm, deviceConnectedKey: "b" })).toBe("happy");
	// La batería cruza el límite hacia abajo sin cargador.
	expect(petEvent({ ...calm, batteryLevel: 21 }, { ...calm, batteryLevel: 20 })).toBe("worried");
	expect(petEvent({ ...calm, batteryLevel: 20 }, { ...calm, batteryLevel: 19 })).toBe(null);
	expect(petEvent({ ...calm, batteryLevel: 21, charging: true }, { ...calm, batteryLevel: 20, charging: true })).toBe(null);
	// Conectar el cargador con batería baja alegra, no preocupa.
	expect(petEvent({ ...calm, batteryLevel: 21 }, { ...calm, batteryLevel: 20, charging: true })).toBe("happy");
});

test("las burbujas del lado solo corren al pollito cuando cuelga, no cuando está sentado", () => {
	const on = { enabled: true, notchVisible: true, notchHidden: false, inside: true, pillWidth: 208 };
	// Sentado dentro de la píldora: una burbuja al lado no lo mueve.
	expect(petPlacement({ ...on, bubbleRoom: 54 })).toEqual({ posture: "sit", left: -102 });
	// Colgando al lado: deja libre el espacio de la burbuja.
	expect(petPlacement({ ...on, inside: false, pillWidth: 360, bubbleRoom: 54 })).toEqual({ posture: "hang", left: -286 });
	// Escondido el notch no hay burbujas: se queda en su sitio.
	expect(petPlacement({ ...on, notchHidden: true, bubbleRoom: 54 })).toEqual({ posture: "hang", left: -74 });
});

test("el cuadro que recibe clics es más angosto que el dibujo, para no tapar lo de al lado", () => {
	// El cuerpo ocupa el centro del dibujo; a cada lado quedan 7 px de aire que no deben recibir clics.
	expect(petClickBox({ x: 886, y: 0, width: 44, height: 42 }, 1)).toEqual({ x: 893, y: 0, width: 30, height: 42 });
	expect(petClickBox({ x: 800, y: 0, width: 88, height: 84 }, 2)).toEqual({ x: 814, y: 0, width: 60, height: 84 });
});
