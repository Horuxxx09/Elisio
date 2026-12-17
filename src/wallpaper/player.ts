import type { Fit, WallpaperEntry } from "./types";

/** Where the `fondo://` protocol lives on Windows (WebView2 maps custom schemes to http://<scheme>.localhost). */
export const FONDO_ORIGIN = "http://fondo.localhost";

export type PlayerPlan =
	| { tag: "video"; src: string; fit: Fit; start: number; muted: boolean; volume: number }
	| { tag: "img"; src: string; fit: Fit }
	| { tag: "iframe"; src: string };

/** URL of a file inside a wallpaper's folder. */
/** Milliseconds to wait before reporting a stream error, so two reports are at least `minGap` apart. */
export function errorReportWait(now: number, lastReportAt: number, minGap: number): number {
	return Math.max(0, Math.min(minGap, lastReportAt + minGap - now));
}

/** While paused, a page or GIF is covered by a picture of its last frame (so the desktop never shows Windows' own background). */
export function shouldOverlayFrozenFrame(input: { paused: boolean; freeze: boolean; showsPageOrImage: boolean }): boolean {
	return input.paused && input.freeze && input.showsPageOrImage;
}

export function fondoUrl(id: string, file: string): string {
	return `${FONDO_ORIGIN}/${encodeURIComponent(id)}/${file.split("/").map(encodeURIComponent).join("/")}`;
}

export function objectFit(fit: Fit): "cover" | "contain" | "fill" {
	return fit === "fit" ? "contain" : fit === "stretch" ? "fill" : "cover";
}

/** What to put in the wallpaper window for an entry, or `null` when there is nothing to show yet. */
export function playerPlan(
	entry: WallpaperEntry,
	opts: { fit: Fit; volume: number; streamUrl?: string }
): PlayerPlan | null {
	const volume = Math.min(100, Math.max(0, opts.volume));
	switch (entry.kind) {
		case "video":
			return {
				tag: "video",
				src: fondoUrl(entry.id, entry.fileName),
				fit: opts.fit,
				start: 0,
				muted: volume === 0,
				volume: volume / 100
			};
		case "youtube":
			return opts.streamUrl
				? {
						tag: "video",
						src: opts.streamUrl,
						fit: opts.fit,
						start: entry.startSeconds ?? 0,
						muted: volume === 0,
						volume: volume / 100
					}
				: null;
		case "gif":
		case "picture":
			return { tag: "img", src: fondoUrl(entry.id, entry.fileName), fit: opts.fit };
		case "web":
			return { tag: "iframe", src: /^https?:\/\//i.test(entry.fileName) ? entry.fileName : fondoUrl(entry.id, entry.fileName) };
		default:
			return null;
	}
}
