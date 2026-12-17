/** Mirrors `WallpaperEntry` in src-tauri/src/wallpaper_library.rs (serde, camelCase). */
export type WallpaperKind = "web" | "video" | "gif" | "picture" | "youtube" | "unsupported";

export interface WallpaperEntry {
	id: string;
	title: string;
	kind: WallpaperKind;
	/** A file inside the wallpaper's folder, or a URL for web and YouTube links. */
	fileName: string;
	thumbnail: string | null;
	startSeconds: number | null;
}

export type Fit = "fill" | "fit" | "stretch";

/** Mirrors `WallpaperStatus` in src-tauri/src/wallpaper.rs. */
export interface WallpaperStatus {
	current: string | null;
	paused: boolean;
	state: "idle" | "connecting" | "converting" | "ok" | "error";
	message: string | null;
}

/** Mirrors `PropKind` in src-tauri/src/wallpaper_properties.rs (serde tag "type", camelCase). */
export type PropertyKind =
	| { type: "slider"; min: number; max: number; step: number }
	| { type: "checkbox" }
	| { type: "color" }
	| { type: "dropdown"; items: string[] }
	| { type: "folderDropdown"; folder: string; filter: string; items: string[] }
	| { type: "textbox" }
	| { type: "label" };

/** One control a web wallpaper offers. `value` is a number (slider, dropdown index), boolean, or string. */
export interface WallpaperProperty {
	name: string;
	kind: PropertyKind;
	text: string;
	value: number | boolean | string;
}
