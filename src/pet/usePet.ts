import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
	NO_POKES,
	petBox,
	petEvent,
	petLook,
	petMood,
	petPlacement,
	poke,
	type PetFacts,
	type PetMood,
	type PetPosture,
	type PokeState
} from "./petState";

export interface PetInput extends PetFacts {
	enabled: boolean;
	notchVisible: boolean;
	notchHidden: boolean;
	inside: boolean;
	pillWidth: number;
	/** Width taken by the bubbles beside the pill, on the mascot's side. */
	bubbleRoom: number;
	/** Elisio's own size setting (the notch's CSS zoom). */
	zoom: number;
	musicPlaying: boolean;
	timerRunning: boolean;
}

export interface Pet {
	placement: { posture: PetPosture; left: number } | null;
	mood: PetMood;
	/**
	 * Where the pupils point. A ref, not state: it changes with every move of
	 * the cursor, and the notch must not redraw for that.
	 */
	lookRef: { readonly current: { x: number; y: number } | null };
	onPoke: () => void;
}

/** Points the pupils of the mascot drawn inside `root`, if its eyes are open. */
export function aimPetEyes(root: ParentNode | null, look: { x: number; y: number } | null) {
	const eyes = root?.querySelector<SVGGElement>(".look");
	if (eyes) eyes.style.transform = look ? `translate(${look.x}px, ${look.y}px)` : "";
}

/** Moods in which the eyes are open and free to follow the cursor. */
const WATCHFUL: ReadonlySet<PetMood> = new Set<PetMood>(["idle", "music", "worried"]);
/** How often the cursor is read: while it moves, once it rests, and asleep. */
const TICK_MS = 80;
const RESTING_TICK_MS = 250;
const ASLEEP_TICK_MS = 500;
const RESTING_AFTER_MS = 2000;
/** Readings settle after launch; a charger already plugged in is not news. */
const STARTUP_QUIET_MS = 5000;

/**
 * The mascot's brain: gathers what the notch already knows, reads the cursor
 * from the backend while the mascot is on screen, and says where it goes,
 * what mood it shows and where it looks. Off screen it does nothing at all.
 */
export function usePet(input: PetInput): Pet {
	const placement = petPlacement(input);
	const shown = placement !== null;
	const left = placement?.left ?? 0;

	const [mood, setMood] = useState<PetMood>("idle");
	const lookRef = useRef<{ x: number; y: number } | null>(null);

	const startedAt = useRef(performance.now());
	const pokes = useRef<PokeState>(NO_POKES);
	const happyAt = useRef<number | null>(null);
	const worriedAt = useRef<number | null>(null);
	const lastMoveAt = useRef(performance.now());
	const lastCursor = useRef<[number, number] | null>(null);
	const facts = useRef<PetFacts | null>(null);
	// The latest inputs, for the timer below to read without restarting.
	const live = useRef({ input, left });
	live.current = { input, left };

	const recompute = useCallback((now: number): PetMood => {
		const { input: current } = live.current;
		const next = petMood({
			now,
			pokes: pokes.current,
			happyAt: happyAt.current,
			worriedAt: worriedAt.current,
			timerRunning: current.timerRunning,
			musicPlaying: current.musicPlaying,
			lastMoveAt: lastMoveAt.current,
			batteryLow: current.batteryLevel <= current.lowBatteryThreshold && !current.charging
		});
		setMood((prev) => (prev === next ? prev : next));
		return next;
	}, []);

	// Sudden changes: something to cheer, or the battery running low.
	useEffect(() => {
		const next: PetFacts = {
			timerFinished: input.timerFinished,
			charging: input.charging,
			deviceConnectedKey: input.deviceConnectedKey,
			batteryLevel: input.batteryLevel,
			lowBatteryThreshold: input.lowBatteryThreshold
		};
		const event = petEvent(facts.current, next);
		facts.current = next;
		const now = performance.now();
		if (event && now - startedAt.current >= STARTUP_QUIET_MS) {
			if (event === "happy") happyAt.current = now;
			else worriedAt.current = now;
		}
		if (shown) recompute(now);
	}, [
		input.timerFinished,
		input.charging,
		input.deviceConnectedKey,
		input.batteryLevel,
		input.lowBatteryThreshold,
		input.timerRunning,
		input.musicPlaying,
		shown,
		recompute
	]);

	// While on screen: read the cursor, notice when it rests, aim the eyes.
	useEffect(() => {
		if (!shown) {
			lookRef.current = null;
			return;
		}
		let cancelled = false;
		let timer: ReturnType<typeof setTimeout> | undefined;
		// Coming back on screen counts as activity: it does not wake up asleep
		// just because nothing could be read while it was away.
		lastMoveAt.current = performance.now();

		const tick = async () => {
			const cursor = await invoke<[number, number] | null>("pet_cursor").catch(() => null);
			if (cancelled) return;
			const now = performance.now();
			const last = lastCursor.current;
			if (cursor && (!last || last[0] !== cursor[0] || last[1] !== cursor[1])) {
				lastCursor.current = cursor;
				lastMoveAt.current = now;
			}
			const current = recompute(now);
			if (cursor && WATCHFUL.has(current)) {
				const { input: latest, left: latestLeft } = live.current;
				const ratio = window.devicePixelRatio || 1;
				const box = petBox(window.innerWidth, latest.zoom, latestLeft);
				const aim = petLook(box, cursor[0] / ratio, cursor[1] / ratio);
				const prev = lookRef.current;
				if (!prev || Math.abs(prev.x - aim.x) >= 0.12 || Math.abs(prev.y - aim.y) >= 0.12) {
					lookRef.current = aim;
					aimPetEyes(document.querySelector(".pet-chick"), aim);
				}
			} else if (lookRef.current !== null) {
				lookRef.current = null;
				aimPetEyes(document.querySelector(".pet-chick"), null);
			}
			const wait =
				current === "sleep"
					? ASLEEP_TICK_MS
					: now - lastMoveAt.current > RESTING_AFTER_MS && now >= pokes.current.laughUntil
						? RESTING_TICK_MS
						: TICK_MS;
			timer = setTimeout(tick, wait);
		};
		tick();

		return () => {
			cancelled = true;
			if (timer !== undefined) clearTimeout(timer);
		};
	}, [shown, recompute]);

	const onPoke = useCallback(() => {
		const now = performance.now();
		pokes.current = poke(pokes.current, now);
		// A click is activity too: it wakes it up.
		lastMoveAt.current = now;
		recompute(now);
	}, [recompute]);

	return { placement, mood, lookRef, onPoke };
}
