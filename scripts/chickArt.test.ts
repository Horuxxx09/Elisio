import { expect, test } from "bun:test";
import { chickSvg } from "../src/pet/chickArt";

const MOODS = ["idle", "worried", "sleep", "music", "focus", "happy", "laugh", "angry"] as const;

test("cada ánimo y postura produce un SVG completo y distinto", () => {
	const seen = new Set<string>();
	for (const mood of MOODS) for (const posture of ["hang", "sit"] as const) {
		const svg = chickSvg(mood, posture);
		expect(svg.startsWith("<svg")).toBe(true);
		expect(svg.endsWith("</svg>")).toBe(true);
		expect(svg).not.toContain("undefined");
		expect(svg).not.toContain("NaN");
		seen.add(svg.replace(/id="[^"]+"|url\(#[^)]+\)/g, ""));
	}
	expect(seen.size).toBe(16);
});

test("solo los ánimos despiertos y tranquilos siguen el cursor", () => {
	for (const mood of ["idle", "music", "worried"] as const) expect(chickSvg(mood, "hang")).toContain('class="look"');
	for (const mood of ["sleep", "happy", "laugh", "angry", "focus"] as const) expect(chickSvg(mood, "sit")).not.toContain('class="look"');
});
