import { expect, test } from "bun:test";
import { addMenuOptions, sortEntries, statusLabelKey } from "../src/panels/wallpaperPanelState";
import type { WallpaperEntry } from "../src/wallpaper/types";

const entry = (id: string, title: string): WallpaperEntry => ({
	id,
	title,
	kind: "video",
	fileName: "a.mp4",
	thumbnail: null,
	startSeconds: null
});

test("sortEntries puts the active wallpaper first", () => {
	const sorted = sortEntries([entry("a", "Árbol"), entry("b", "Mar"), entry("c", "Zorro")], "c");
	expect(sorted.map((e) => e.id)).toEqual(["c", "a", "b"]);
});

test("sortEntries orders by title ignoring accents and case", () => {
	const sorted = sortEntries([entry("z", "zorro"), entry("a", "Árbol"), entry("m", "mar"), entry("n", "Nube")], null);
	expect(sorted.map((e) => e.title)).toEqual(["Árbol", "mar", "Nube", "zorro"]);
});

test("sortEntries does not change its input and survives an unknown active id", () => {
	const input = [entry("b", "B"), entry("a", "A")];
	const sorted = sortEntries(input, "missing");
	expect(sorted.map((e) => e.id)).toEqual(["a", "b"]);
	expect(input.map((e) => e.id)).toEqual(["b", "a"]);
});

test("addMenuOptions offers Lively only when it is installed", () => {
	expect(addMenuOptions(false)).toEqual(["file", "youtube"]);
	expect(addMenuOptions(true)).toEqual(["file", "youtube", "lively"]);
});

test("statusLabelKey maps each state to a message, and idle/ok to nothing", () => {
	expect(statusLabelKey("connecting")).toBe("notch.wallpapers.connecting");
	expect(statusLabelKey("converting")).toBe("notch.wallpapers.converting");
	expect(statusLabelKey("error")).toBe("notch.wallpapers.error");
	expect(statusLabelKey("idle")).toBeNull();
	expect(statusLabelKey("ok")).toBeNull();
});
