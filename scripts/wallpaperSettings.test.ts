import { expect, test } from "bun:test";
import { shouldAutostart } from "../src/settings/wallpaperSettings";

const exists = () => true;

test("autostart brings back the remembered wallpaper", () => {
	expect(shouldAutostart("true", "abc", exists)).toBe("abc");
});

test("a missing autostart setting counts as on", () => {
	expect(shouldAutostart(null, "abc", exists)).toBe("abc");
});

test("autostart off never starts anything", () => {
	expect(shouldAutostart("false", "abc", exists)).toBeNull();
});

test("nothing remembered, nothing to start", () => {
	expect(shouldAutostart("true", "", exists)).toBeNull();
	expect(shouldAutostart("true", null, exists)).toBeNull();
});

test("a wallpaper that was removed from the library does not start", () => {
	expect(shouldAutostart("true", "gone", () => false)).toBeNull();
});
