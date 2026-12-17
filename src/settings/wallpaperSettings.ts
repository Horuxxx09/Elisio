import { invoke } from "@tauri-apps/api/core";
import type { Fit } from "../wallpaper/types";

export const WALLPAPER_KEYS = {
	current: "bloom-wallpaper-current",
	autostart: "bloom-wallpaper-autostart",
	volume: "bloom-wallpaper-volume",
	fit: "bloom-wallpaper-fit",
	pauseOnBattery: "bloom-wallpaper-pause-battery"
} as const;

export interface WallpaperSettings {
	current: string;
	autostart: boolean;
	/** 0–100. */
	volume: number;
	fit: Fit;
	pauseOnBattery: boolean;
}

const asFit = (value: string | null): Fit => (value === "fit" || value === "stretch" ? value : "fill");

export function readWallpaperSettings(): WallpaperSettings {
	const volume = Number(localStorage.getItem(WALLPAPER_KEYS.volume) ?? "0");
	return {
		current: localStorage.getItem(WALLPAPER_KEYS.current) ?? "",
		autostart: localStorage.getItem(WALLPAPER_KEYS.autostart) !== "false",
		volume: Number.isFinite(volume) ? Math.min(100, Math.max(0, volume)) : 0,
		fit: asFit(localStorage.getItem(WALLPAPER_KEYS.fit)),
		pauseOnBattery: localStorage.getItem(WALLPAPER_KEYS.pauseOnBattery) === "true"
	};
}

/** Saves one setting for every window (same path as the Settings window uses). */
export async function saveWallpaperSetting(key: string, value: string): Promise<void> {
	await invoke("save_setting", { key, value });
	localStorage.setItem(key, value);
}

/** The wallpaper to put on when Elisio opens, or `null` for none. A missing autostart setting counts as on. */
export function shouldAutostart(autostart: string | null, current: string | null, exists: (id: string) => boolean): string | null {
	if (autostart === "false" || !current) return null;
	return exists(current) ? current : null;
}
