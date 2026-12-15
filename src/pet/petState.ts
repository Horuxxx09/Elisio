/** Pure rules for the notch mascot: what mood it shows and where it sits. */

export type PetMood =
	| "idle"
	| "worried"
	| "sleep"
	| "music"
	| "focus"
	| "happy"
	| "laugh"
	| "angry";
export type PetPosture = "hang" | "sit";

export const ANGRY_CLICKS = 5;
export const ANGRY_WINDOW_MS = 4000;
export const ANGRY_MS = 6000;
export const LAUGH_MS = 1500;
export const HAPPY_MS = 2000;
export const WORRIED_MS = 6000;
export const SLEEP_AFTER_MS = 180000;
/**
 * Width of the mascot's drawing, and of the slot the closed pill reserves on
 * each side. The drawing has air around the body, so sitting it is lifted by
 * its headroom (PET_SIT_LIFT) and the body fills the 36 px pill.
 */
export const PET_SIZE = 44;
export const PET_SLOT = 42;
export const PET_SIT_LIFT = PET_SIZE * 0.2;

export interface PokeState {
	clicks: number[];
	angryUntil: number;
	laughUntil: number;
}

export const NO_POKES: PokeState = { clicks: [], angryUntil: 0, laughUntil: 0 };

/** A click on the mascot: it laughs, unless the clicks pile up and it gets angry. */
export function poke(state: PokeState, now: number): PokeState {
	if (now < state.angryUntil) return { clicks: [], angryUntil: now + ANGRY_MS, laughUntil: 0 };
	const clicks = [...state.clicks.filter((t) => now - t < ANGRY_WINDOW_MS), now];
	if (clicks.length >= ANGRY_CLICKS) return { clicks: [], angryUntil: now + ANGRY_MS, laughUntil: 0 };
	return { clicks, angryUntil: 0, laughUntil: now + LAUGH_MS };
}

export interface PetSignals {
	now: number;
	pokes: PokeState;
	/** When the last happy event (timer done, charger or device connected) happened. */
	happyAt: number | null;
	/** When the battery last dropped below the low threshold. */
	worriedAt: number | null;
	timerRunning: boolean;
	musicPlaying: boolean;
	lastMoveAt: number;
	/** Battery low and not charging. */
	batteryLow: boolean;
}

const within = (now: number, at: number | null, ms: number) => at !== null && now - at < ms;

/** The first rule that applies wins, from most to least urgent. */
export function petMood(s: PetSignals): PetMood {
	if (s.now < s.pokes.angryUntil) return "angry";
	if (s.now < s.pokes.laughUntil) return "laugh";
	if (within(s.now, s.happyAt, HAPPY_MS)) return "happy";
	if (within(s.now, s.worriedAt, WORRIED_MS)) return "worried";
	if (s.timerRunning) return "focus";
	if (s.musicPlaying) return "music";
	if (s.now - s.lastMoveAt >= SLEEP_AFTER_MS) return "sleep";
	if (s.batteryLow) return "worried";
	return "idle";
}

export interface PetPlacementInput {
	enabled: boolean;
	/** False while a fullscreen app hides the notch entirely. */
	notchVisible: boolean;
	/** The pill is tucked above the screen edge (peek and smart modes). */
	notchHidden: boolean;
	/** The closed pill is showing its normal row, with room for the mascot. */
	inside: boolean;
	pillWidth: number;
	/** Width taken by the bubbles on the mascot's side of the pill, if any. */
	bubbleRoom?: number;
}

/**
 * Where the mascot goes. `left` is the distance in CSS pixels from the screen
 * centre to the mascot's left edge; null means it is not drawn at all.
 */
export function petPlacement(p: PetPlacementInput): { posture: PetPosture; left: number } | null {
	if (!p.enabled || !p.notchVisible) return null;
	if (p.notchHidden) return { posture: "hang", left: -52 - PET_SIZE / 2 };
	if (p.inside) return { posture: "sit", left: -p.pillWidth / 2 + 2 };
	// Beside the pill it hangs past the bubbles; sitting inside, they are not in its way.
	return { posture: "hang", left: -p.pillWidth / 2 - (p.bubbleRoom ?? 0) - 8 - PET_SIZE };
}

/** Height of the mascot's box: as far down as it reaches when it hangs. */
export const PET_HEIGHT = 42;
/** How far the pupils travel, in the drawing's own units (it is 120 wide). */
export const LOOK_MAX_X = 3.4;
export const LOOK_MAX_Y = 2.8;

export interface PetBox {
	x: number;
	y: number;
	width: number;
	height: number;
}

/**
 * The mascot's box in the notch window's CSS pixels. `zoom` is Elisio's own
 * size setting, which scales everything from the centre of the screen.
 */
export function petBox(windowWidth: number, zoom: number, left: number): PetBox {
	return {
		x: windowWidth / 2 + left * zoom,
		y: 0,
		width: PET_SIZE * zoom,
		height: PET_HEIGHT * zoom
	};
}

/** Where the pupils go for a cursor at that spot of the window (CSS pixels). */
export function petLook(box: PetBox, cursorX: number, cursorY: number): { x: number; y: number } {
	const dx = cursorX - (box.x + box.width / 2);
	const dy = cursorY - (box.y + box.height / 2);
	const distance = Math.hypot(dx, dy);
	if (distance === 0) return { x: 0, y: 0 };
	// The eyes reach their limit two body widths away; closer, they move less.
	const reach = Math.min(1, distance / (box.width * 2));
	return { x: (dx / distance) * LOOK_MAX_X * reach, y: (dy / distance) * LOOK_MAX_Y * reach };
}

/** What the mascot watches for sudden changes. */
export interface PetFacts {
	timerFinished: boolean;
	charging: boolean;
	/** Id of the device that has just connected, or null. */
	deviceConnectedKey: string | null;
	batteryLevel: number;
	lowBatteryThreshold: number;
}

/**
 * What just happened between two readings: something to cheer (a timer done,
 * the charger or a device connected), the battery running low, or nothing.
 * The first reading has nothing to compare with, so it is never an event.
 */
export function petEvent(prev: PetFacts | null, next: PetFacts): "happy" | "worried" | null {
	if (!prev) return null;
	if (next.timerFinished && !prev.timerFinished) return "happy";
	if (next.charging && !prev.charging) return "happy";
	if (next.deviceConnectedKey !== null && next.deviceConnectedKey !== prev.deviceConnectedKey) return "happy";
	const wasLow = prev.batteryLevel <= prev.lowBatteryThreshold;
	const isLow = next.batteryLevel <= next.lowBatteryThreshold;
	if (isLow && !wasLow && !next.charging) return "worried";
	return null;
}

/** Air on each side of the body inside the drawing, which must not take clicks. */
export const PET_CLICK_INSET = 7;

/**
 * The part of the mascot's box that takes clicks: narrower than the drawing,
 * so a click right beside the body still reaches the window underneath.
 */
export function petClickBox(box: PetBox, zoom: number): PetBox {
	const inset = PET_CLICK_INSET * zoom;
	return { x: box.x + inset, y: box.y, width: box.width - inset * 2, height: box.height };
}
