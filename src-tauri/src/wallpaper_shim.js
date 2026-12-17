// Injected into every web wallpaper page by the fondo:// protocol. The page
// runs inside an iframe, so Elisio cannot call its functions directly: the
// wallpaper window posts messages and this script calls the functions that
// Lively wallpapers define (livelyPropertyListener and friends).
(function () {
	"use strict";
	function call(name, args) {
		var fn = window[name];
		if (typeof fn === "function") {
			try {
				return fn.apply(null, args);
			} catch (error) {
				console.error(name, error);
			}
		}
	}
	function mouse(m) {
		var target = document.elementFromPoint(m.x, m.y) || document.body;
		var init = { clientX: m.x, clientY: m.y, screenX: m.x, screenY: m.y, bubbles: true, cancelable: true, view: window, button: 0, buttons: m.type === "mousedown" ? 1 : 0 };
		target.dispatchEvent(new MouseEvent(m.type, init));
		var pointer = { mousemove: "pointermove", mousedown: "pointerdown", mouseup: "pointerup" }[m.type];
		if (pointer && typeof PointerEvent === "function") {
			target.dispatchEvent(new PointerEvent(pointer, Object.assign({ pointerType: "mouse", isPrimary: true }, init)));
		}
	}
	window.addEventListener("message", function (event) {
		var m = event.data;
		if (event.source !== window.parent || !m || typeof m !== "object") return;
		switch (m.t) {
			case "prop":
				call("livelyPropertyListener", [m.name, m.value]);
				break;
			case "audio":
				call("livelyAudioListener", [m.data]);
				break;
			case "track":
				call("livelyCurrentTrack", [JSON.stringify(m.data)]);
				break;
			case "system":
				call("livelySystemInformation", [JSON.stringify(m.data)]);
				break;
			case "playback":
				call("livelyWallpaperPlaybackChanged", [JSON.stringify({ IsPaused: !!m.paused })]);
				break;
			case "mouse":
				mouse(m);
				break;
		}
	});
	// Tell the wallpaper window the page is ready, so it sends the current state.
	function ready() {
		window.parent.postMessage({ t: "ready" }, "*");
	}
	if (document.readyState === "complete") ready();
	else window.addEventListener("load", ready);
})();
