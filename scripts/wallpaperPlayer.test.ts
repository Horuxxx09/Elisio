import { expect, test } from "bun:test";
import { errorReportWait, shouldOverlayFrozenFrame, fondoUrl, objectFit, playerPlan } from "../src/wallpaper/player";
import type { WallpaperEntry } from "../src/wallpaper/types";

const entry = (over: Partial<WallpaperEntry>): WallpaperEntry => ({
	id: "w1",
	title: "T",
	kind: "video",
	fileName: "clip.mp4",
	thumbnail: null,
	startSeconds: null,
	...over
});
const opts = { fit: "fill" as const, volume: 0 };

test("fondoUrl codifica cada segmento y conserva las barras", () => {
	expect(fondoUrl("w 1", "js/mi canción.js")).toBe("http://fondo.localhost/w%201/js/mi%20canci%C3%B3n.js");
});

test("un video local se reproduce con su ajuste, en silencio con volumen 0", () => {
	const plan = playerPlan(entry({ fileName: "Mi video 4K.mp4" }), opts);
	expect(plan).toEqual({
		tag: "video",
		src: "http://fondo.localhost/w1/Mi%20video%204K.mp4",
		fit: "fill",
		start: 0,
		muted: true,
		volume: 0
	});
});

test("con volumen 40 el video suena a 0,4", () => {
	const plan = playerPlan(entry({}), { fit: "fit", volume: 40 });
	expect(plan).toMatchObject({ tag: "video", muted: false, volume: 0.4, fit: "fit" });
});

test("una página web va en un iframe del protocolo; una URL absoluta va tal cual", () => {
	expect(playerPlan(entry({ kind: "web", fileName: "index.html" }), opts)).toEqual({
		tag: "iframe",
		src: "http://fondo.localhost/w1/index.html"
	});
	expect(playerPlan(entry({ kind: "web", fileName: "https://ejemplo.com/pagina" }), opts)).toEqual({
		tag: "iframe",
		src: "https://ejemplo.com/pagina"
	});
});

test("GIF e imagen van como img", () => {
	expect(playerPlan(entry({ kind: "gif", fileName: "a.gif" }), opts)).toMatchObject({ tag: "img", fit: "fill" });
	expect(playerPlan(entry({ kind: "picture", fileName: "a.png" }), opts)).toMatchObject({ tag: "img" });
});

test("YouTube sin enlace directo no tiene plan; con él empieza en el segundo indicado", () => {
	const yt = entry({ kind: "youtube", fileName: "https://youtu.be/abc?t=582", startSeconds: 582 });
	expect(playerPlan(yt, opts)).toBeNull();
	expect(playerPlan(yt, { ...opts, streamUrl: "https://rr1.googlevideo.com/videoplayback?x=1" })).toEqual({
		tag: "video",
		src: "https://rr1.googlevideo.com/videoplayback?x=1",
		fit: "fill",
		start: 582,
		muted: true,
		volume: 0
	});
});

test("un fondo no compatible no tiene plan", () => {
	expect(playerPlan(entry({ kind: "unsupported" }), opts)).toBeNull();
});

test("objectFit traduce los tres ajustes", () => {
	expect(objectFit("fill")).toBe("cover");
	expect(objectFit("fit")).toBe("contain");
	expect(objectFit("stretch")).toBe("fill");
});

test("un error que llega muy pronto se aplaza en vez de perderse", () => {
	expect(errorReportWait(100_000, 0, 10_000)).toBe(0);
	expect(errorReportWait(100_000, 95_000, 10_000)).toBe(5_000);
	expect(errorReportWait(100_000, 100_000, 10_000)).toBe(10_000);
	expect(errorReportWait(200_000, 100_000, 10_000)).toBe(0);
});

test("al pausar, la imagen congelada solo tapa páginas y gifs, y solo si Rust la tiene lista", () => {
	expect(shouldOverlayFrozenFrame({ paused: true, freeze: true, showsPageOrImage: true })).toBe(true);
	expect(shouldOverlayFrozenFrame({ paused: true, freeze: false, showsPageOrImage: true })).toBe(false);
	expect(shouldOverlayFrozenFrame({ paused: true, freeze: true, showsPageOrImage: false })).toBe(false);
	expect(shouldOverlayFrozenFrame({ paused: false, freeze: true, showsPageOrImage: true })).toBe(false);
});
