/**
 * The page inside the wallpaper window. That window has no Tauri IPC, so it
 * learns what to play by asking the `fondo://` protocol (`/__plan`), and
 * Rust talks to it through `window.__elisio.deliver(message)`.
 */
import { errorReportWait, shouldOverlayFrozenFrame, FONDO_ORIGIN, objectFit, playerPlan, type PlayerPlan } from "./player";
import type { Fit, WallpaperEntry } from "./types";

interface Plan {
	entry: WallpaperEntry | null;
	fit: Fit;
	volume: number;
	streamUrl: string | null;
}

const stage = document.getElementById("stage") as HTMLElement;
let media: HTMLVideoElement | HTMLImageElement | null = null;
let frame: HTMLIFrameElement | null = null;
let frozenImage: HTMLImageElement | null = null;
let paused = false;
let lastStreamErrorAt = 0;
let errorTimer: ReturnType<typeof setTimeout> | null = null;

function report(kind: string) {
	void fetch(`${FONDO_ORIGIN}/__report?kind=${kind}`, { mode: "no-cors" }).catch(() => {});
}

function clear() {
	if (errorTimer !== null) clearTimeout(errorTimer);
	errorTimer = null;
	stage.replaceChildren();
	frozenImage = null;
	media = null;
	frame = null;
}

function fill(el: HTMLElement) {
	Object.assign(el.style, { position: "absolute", inset: "0", width: "100%", height: "100%", border: "0" });
}

function show(plan: PlayerPlan) {
	clear();
	if (plan.tag === "iframe") {
		const iframe = document.createElement("iframe");
		fill(iframe);
		iframe.allow = "autoplay";
		// A wallpaper is someone else's page: it can run scripts but cannot navigate Elisio's own page.
		iframe.sandbox.add("allow-scripts", "allow-same-origin");
		iframe.src = plan.src;
		stage.append(iframe);
		frame = iframe;
		return;
	}
	if (plan.tag === "img") {
		const img = document.createElement("img");
		fill(img);
		img.style.objectFit = objectFit(plan.fit);
		img.src = plan.src;
		stage.append(img);
		media = img;
		return;
	}
	const video = document.createElement("video");
	fill(video);
	video.style.objectFit = objectFit(plan.fit);
	video.loop = true;
	video.playsInline = true;
	video.muted = plan.muted;
	video.volume = plan.volume;
	video.addEventListener("loadedmetadata", () => {
		if (plan.start > 0) video.currentTime = plan.start;
	});
	video.addEventListener("error", () => {
		// At most one report every 10 s, so a dead file or link does not loop. An error that comes
		// sooner is postponed, not dropped: otherwise a new link that fails at once would never be retried.
		if (errorTimer !== null) return;
		const send = () => {
			errorTimer = null;
			lastStreamErrorAt = Date.now();
			// A local file the browser cannot decode (error 4) is converted by Rust; a remote stream is asked for again.
			const local = plan.src.startsWith(FONDO_ORIGIN);
			report(local && video.error?.code === MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED ? "codec-error" : "stream-error");
		};
		const wait = errorReportWait(Date.now(), lastStreamErrorAt, 10_000);
		if (wait === 0) send();
		else errorTimer = setTimeout(send, wait);
	});
	video.src = plan.src;
	stage.append(video);
	media = video;
	if (!paused) void video.play().catch(() => {});
}

async function load() {
	let plan: Plan;
	try {
		plan = (await (await fetch(`${FONDO_ORIGIN}/__plan`, { cache: "no-store" })).json()) as Plan;
	} catch {
		return;
	}
	if (!plan.entry) return clear();
	const next = playerPlan(plan.entry, { fit: plan.fit, volume: plan.volume, streamUrl: plan.streamUrl ?? undefined });
	if (next) show(next);
	else clear();
}

/** The live page or GIF (what a frozen picture stands in for). */
function liveElement(): HTMLElement | null {
	return frame ?? (media instanceof HTMLImageElement ? media : null);
}

function hideFrozenFrame() {
	frozenImage?.remove();
	frozenImage = null;
	const live = liveElement();
	if (live) live.style.display = "";
}

function showFrozenFrame() {
	hideFrozenFrame();
	const image = document.createElement("img");
	fill(image);
	image.style.objectFit = "fill";
	image.style.zIndex = "2";
	// The live page is hidden only once the picture is there, so nothing blinks. A hidden page stops drawing.
	image.addEventListener("load", () => {
		const live = liveElement();
		if (paused && live) live.style.display = "none";
	});
	image.src = `${FONDO_ORIGIN}/__freeze.png?t=${Date.now()}`;
	stage.append(image);
	frozenImage = image;
}

function setPaused(value: boolean, freeze = false) {
	paused = value;
	if (media instanceof HTMLVideoElement) void (value ? media.pause() : media.play().catch(() => {}));
	frame?.contentWindow?.postMessage({ t: "playback", paused: value }, "*");
	if (shouldOverlayFrozenFrame({ paused: value, freeze, showsPageOrImage: liveElement() !== null })) showFrozenFrame();
	else hideFrozenFrame();
}

function deliver(message: { t: string; [key: string]: unknown }) {
	switch (message.t) {
		case "reload":
			return void load();
		case "pause":
			return setPaused(Boolean(message.paused), Boolean(message.freeze));
		case "volume":
			if (media instanceof HTMLVideoElement) {
				const volume = Number(message.value);
				media.muted = volume === 0;
				media.volume = Math.min(1, Math.max(0, volume / 100));
			}
			return;
		case "fit":
			if (media) media.style.objectFit = objectFit(message.value as Fit);
			return;
		default:
			// Properties, audio, track, system and mouse go to the page inside the iframe.
			frame?.contentWindow?.postMessage(message, "*");
	}
}

window.addEventListener("message", (event) => {
	if (frame && event.source === frame.contentWindow && (event.data as { t?: string })?.t === "ready") report("ready");
});

(window as unknown as { __elisio: { deliver: typeof deliver } }).__elisio = { deliver };
void load();
