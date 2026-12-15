import { invoke } from "@tauri-apps/api/core";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";

const KEY = "bloom-clipboard-history-v2";
const OLD_KEY = "bloom-clipboard-history";
const MAX_ITEMS = 30;
const MAX_IMAGES = 12;
const MAX_LEN = 2000;

export type ClipItem =
	| { kind: "text"; text: string }
	| { kind: "image"; id: string; width: number; height: number; thumb: string };

interface CapturedImage {
	id: string;
	width: number;
	height: number;
	thumb: string;
}

type Listener = (items: ClipItem[]) => void;
const listeners = new Set<Listener>();
let started = false;
let busy = false;
let lastSeq: number | null = null;

export const clipItemKey = (item: ClipItem) =>
	item.kind === "text" ? `t:${item.text}` : `i:${item.id}`;

function isClipItem(x: unknown): x is ClipItem {
	if (!x || typeof x !== "object") return false;
	const item = x as Record<string, unknown>;
	if (item.kind === "text") return typeof item.text === "string";
	return item.kind === "image" && typeof item.id === "string" && typeof item.thumb === "string";
}

export function getClipboardHistory(): ClipItem[] {
	try {
		const raw = localStorage.getItem(KEY);
		if (raw !== null) {
			const parsed = JSON.parse(raw);
			return Array.isArray(parsed) ? parsed.filter(isClipItem) : [];
		}
		// First run after the text-only history: keep what it had.
		const old = JSON.parse(localStorage.getItem(OLD_KEY) ?? "[]");
		return Array.isArray(old)
			? old.filter((x) => typeof x === "string").map((text) => ({ kind: "text", text }))
			: [];
	} catch {
		return [];
	}
}

function deleteImages(items: ClipItem[]) {
	const ids = items.flatMap((x) => (x.kind === "image" ? [x.id] : []));
	if (ids.length > 0) invoke("clipboard_delete_images", { ids }).catch(() => {});
}

/** Stores the list, trimmed to its limits, and deletes the files of images that fell out. */
function save(next: ClipItem[]) {
	let images = 0;
	const kept: ClipItem[] = [];
	const dropped: ClipItem[] = [];
	for (const item of next) {
		const isImage = item.kind === "image";
		if (kept.length >= MAX_ITEMS || (isImage && images >= MAX_IMAGES)) {
			dropped.push(item);
			continue;
		}
		if (isImage) images += 1;
		kept.push(item);
	}
	deleteImages(dropped);
	localStorage.setItem(KEY, JSON.stringify(kept));
	listeners.forEach((l) => l(kept));
}

export function subscribeClipboardHistory(l: Listener): () => void {
	listeners.add(l);
	return () => listeners.delete(l);
}

export function clearClipboardHistory() {
	deleteImages(getClipboardHistory());
	save([]);
}

export function removeClipboardItem(item: ClipItem) {
	const key = clipItemKey(item);
	if (item.kind === "image") deleteImages([item]);
	save(getClipboardHistory().filter((x) => clipItemKey(x) !== key));
}

/** Puts a history item back on the clipboard and moves it to the top. */
export async function copyFromHistory(item: ClipItem) {
	busy = true;
	try {
		if (item.kind === "text") await writeText(item.text);
		else await invoke("clipboard_copy_image", { id: item.id });
		// Our own write must not come back as a new item.
		lastSeq = await invoke<number>("clipboard_sequence");
		const key = clipItemKey(item);
		save([item, ...getClipboardHistory().filter((x) => clipItemKey(x) !== key)]);
	} finally {
		busy = false;
	}
}

async function capture(firstRun: boolean) {
	let text = "";
	try {
		text = (await readText())?.trim() ?? "";
	} catch {
		// No text on the clipboard.
	}
	if (text) {
		if (text.length > MAX_LEN) return;
		const history = getClipboardHistory();
		const first = history[0];
		if (first?.kind === "text" && first.text === text) return;
		save([
			{ kind: "text", text },
			...history.filter((x) => !(x.kind === "text" && x.text === text))
		]);
		return;
	}
	// Whatever image was already there when Bloom started is not a new copy.
	if (firstRun) return;
	const image = await invoke<CapturedImage | null>("clipboard_capture_image");
	if (!image) return;
	const history = getClipboardHistory();
	const lastImage = history.find((x) => x.kind === "image");
	// Some apps touch the clipboard twice for one copy: keep a single entry.
	if (lastImage?.kind === "image" && lastImage.thumb === image.thumb) {
		invoke("clipboard_delete_images", { ids: [image.id] }).catch(() => {});
		return;
	}
	save([{ kind: "image", ...image }, ...history]);
}

/** Watches the system clipboard while Bloom runs and keeps the latest text and image copies. */
export function startClipboardWatcher() {
	if (started) return;
	started = true;
	const tick = async () => {
		if (busy) return;
		busy = true;
		try {
			const seq = await invoke<number>("clipboard_sequence");
			if (seq === lastSeq) return;
			const firstRun = lastSeq === null;
			lastSeq = seq;
			await capture(firstRun);
		} catch {
			// Clipboard busy or unreadable: try again on the next tick.
		} finally {
			busy = false;
		}
	};
	void tick();
	setInterval(tick, 1000);
}
