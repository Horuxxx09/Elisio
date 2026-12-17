import type { WallpaperEntry, WallpaperStatus } from "../wallpaper/types";

const sortKey = (title: string) => title.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** The active wallpaper first, then the rest by title (accents and case ignored). */
export function sortEntries(entries: WallpaperEntry[], current: string | null): WallpaperEntry[] {
	return [...entries].sort((a, b) => {
		if (a.id === current) return -1;
		if (b.id === current) return 1;
		return sortKey(a.title).localeCompare(sortKey(b.title));
	});
}

export type AddOption = "file" | "youtube" | "lively";

export function addMenuOptions(hasLively: boolean): AddOption[] {
	return hasLively ? ["file", "youtube", "lively"] : ["file", "youtube"];
}

/** Translation key for the line shown under the toolbar, or `null` when there is nothing to say. */
export function statusLabelKey(state: WallpaperStatus["state"]): string | null {
	switch (state) {
		case "connecting":
			return "notch.wallpapers.connecting";
		case "converting":
			return "notch.wallpapers.converting";
		case "error":
			return "notch.wallpapers.error";
		default:
			return null;
	}
}
