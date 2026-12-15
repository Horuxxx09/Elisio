/**
 * The mascot's drawing: a white chick built from SVG pieces, one face per
 * mood and one body per posture. Returns markup as text so it can be checked
 * without a DOM; PetChick.tsx puts it on screen and pet.css animates it.
 */
import type { PetMood, PetPosture } from "./petState";

const K = {
	body: "#FFFDF8",
	shade: "#F1E3D1",
	line: "#8B5E3C",
	cheek: "#FFB3B3",
	beak: "#FFA63D",
	beakLine: "#C7701F",
	eye: "#3A2A22",
	pink: "#F6A9BC"
};
const S = `stroke="${K.line}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"`;
const INK = `fill="none" stroke="${K.eye}" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"`;
const BODY = "M50 14 C73 14 87 35 87 59 C87 81 71 91 50 91 C29 91 13 81 13 59 C13 35 27 14 50 14Z";
const LYING = "M50 46 C77 46 93 61 93 77 C93 89 77 91 50 91 C23 91 7 89 7 77 C7 61 23 46 50 46Z";
const WING_DOWN = "M0 0 C-9 1 -13 13 -6 21 C-1 20 5 10 0 0Z";
const WING_UP = "M0 0 C9 -2 16 -12 12 -22 C5 -22 -3 -10 0 0Z";
const STAR = "M0 -6 L1.6 -1.6 L6 0 L1.6 1.6 L0 6 L-1.6 1.6 L-6 0 L-1.6 -1.6Z";

export function chickSvg(mood: PetMood, posture: PetPosture): string {
	const gid = `pet-${mood}-${posture}-g`;
	const fill = `fill="url(#${gid})"`;
	const defs = `<defs><radialGradient id="${gid}" cx=".38" cy=".3" r=".85"><stop offset="0" stop-color="#fff"/><stop offset=".65" stop-color="${K.body}"/><stop offset="1" stop-color="${K.shade}"/></radialGradient></defs>`;

	const tuft = (dy = 0) =>
		`<path transform="translate(0 ${dy})" d="M42 19 C38 9 46 5 48.5 13 C49 3 58 4 55 13 C60 7 65 13 58 20Z" ${fill} ${S}/>`;
	const body = `<path d="${BODY}" ${fill} ${S}/>`;
	const cheekColor = mood === "angry" ? "#FF7B6B" : K.cheek;
	const cheekAlpha = mood === "angry" || mood === "laugh" ? 0.95 : 0.8;
	const cheeks = (y = 58) =>
		[27.5, 72.5]
			.map(
				(x) =>
					`<ellipse cx="${x}" cy="${y}" rx="5.6" ry="3.6" fill="${cheekColor}" opacity="${cheekAlpha}"/>`
			)
			.join("");
	const eye = (x: number, y: number, r = 4.7) =>
		`<circle cx="${x}" cy="${y}" r="${r}" fill="${K.eye}"/><circle cx="${x + r * 0.34}" cy="${y - r * 0.38}" r="${r * 0.34}" fill="#fff"/>`;
	const openEyes = `<g class="look"><g class="pet-blink">${eye(37, 47)}${eye(63, 47)}</g></g>`;

	const eyes = (): string => {
		switch (mood) {
			case "happy":
				return `<path d="M32 48 Q37 41 42 48" ${INK}/><path d="M58 48 Q63 41 68 48" ${INK}/>`;
			case "laugh":
				return `<path d="M33 43.5 L41 47.5 L33 51.5" ${INK}/><path d="M67 43.5 L59 47.5 L67 51.5" ${INK}/>`;
			case "sleep":
				return `<path d="M32 47 Q37 52 42 47" ${INK}/><path d="M58 47 Q63 52 68 47" ${INK}/>`;
			case "focus":
				return `<g transform="translate(0 2.4)">${eye(37, 47)}${eye(63, 47)}</g>`;
			case "angry":
				return `<g transform="translate(3.2 1.6)">${eye(37, 47, 3.7)}${eye(63, 47, 3.7)}</g><path d="M29 38.5 L43 43" ${INK}/><path d="M71 38.5 L57 43" ${INK}/>`;
			case "worried":
				return `${openEyes}<path d="M31 41.5 L42 38" ${INK}/><path d="M69 41.5 L58 38" ${INK}/>`;
			default:
				return openEyes;
		}
	};

	const beak = (y = 0): string => {
		const open = mood === "happy" || mood === "laugh";
		const scale = mood === "worried" ? 0.78 : 1;
		const shape = open
			? `<path d="M44 53 Q50 50 56 53 Q54 64 50 64 Q46 64 44 53Z" fill="#B5483A" stroke="${K.beakLine}" stroke-width="1.6" stroke-linejoin="round"/><ellipse cx="50" cy="60.5" rx="2.6" ry="1.8" fill="#F28B82"/><path d="M44 53 Q50 50 56 53 Q50 57 44 53Z" fill="${K.beak}" stroke="${K.beakLine}" stroke-width="1.6" stroke-linejoin="round"/>`
			: `<path d="M44.5 54 Q50 50.5 55.5 54 Q50 62 44.5 54Z" fill="${K.beak}" stroke="${K.beakLine}" stroke-width="1.6" stroke-linejoin="round"/>`;
		return `<g transform="translate(50 ${55 + y}) scale(${scale}) translate(-50 -55)">${shape}</g>`;
	};

	const wingDown = (right: boolean) =>
		`<g transform="translate(${right ? 84 : 16} 53)${right ? " scale(-1 1)" : ""}"><path d="${WING_DOWN}" ${fill} ${S}/></g>`;
	const wingUp = (right: boolean, seconds: number) =>
		`<g transform="translate(${right ? 84 : 16} 51)${right ? "" : " scale(-1 1)"}"><g><path d="${WING_UP}" ${fill} ${S}/><animateTransform attributeName="transform" type="rotate" values="-12;16;-12" dur="${seconds}s" repeatCount="indefinite"/></g></g>`;
	const foot = (x: number) =>
		`<ellipse cx="${x}" cy="89.5" rx="7.2" ry="3.9" fill="${K.beak}" stroke="${K.beakLine}" stroke-width="1.6"/><path d="M${x - 2.4} 88 v3 M${x + 2.4} 88 v3" stroke="${K.beakLine}" stroke-width="1.2" stroke-linecap="round"/>`;
	const feet = foot(37) + foot(63);
	const star = (x: number, y: number, s: number, delay: string) =>
		`<g transform="translate(${x} ${y}) scale(${s})"><path class="pet-tw ${delay}" d="${STAR}" fill="#FFD66B" stroke="#D9A53A" stroke-width=".9" stroke-linejoin="round"/></g>`;
	const headphones = () => {
		const band = "M20 46 C17 6 83 6 80 46";
		return (
			`<path d="${band}" fill="none" stroke="${K.line}" stroke-width="8.4" stroke-linecap="round"/><path d="${band}" fill="none" stroke="${K.pink}" stroke-width="4.4" stroke-linecap="round"/>` +
			`<rect x="9.5" y="38" width="13" height="22" rx="6.5" fill="${K.pink}" ${S}/><rect x="77.5" y="38" width="13" height="22" rx="6.5" fill="${K.pink}" ${S}/>`
		);
	};
	const pencil = `<g><animateTransform attributeName="transform" type="translate" values="0 0;2.5 .6;0 0" dur=".5s" repeatCount="indefinite"/><path d="M80 62 L69 84" stroke="${K.line}" stroke-width="6" stroke-linecap="round"/><path d="M80 62 L69 84" stroke="#FFD66B" stroke-width="3.4" stroke-linecap="round"/><path d="M69.9 82.2 L68.4 86.2" stroke="${K.eye}" stroke-width="2.2" stroke-linecap="round"/></g>`;
	const writingWing = `<g transform="translate(83 57) scale(-1 1) rotate(-18)"><path d="${WING_DOWN}" ${fill} ${S}/></g>`;
	const zs = (x: number, y: number) =>
		`<text class="pet-z" x="${x}" y="${y}" font-size="13" font-weight="800" font-family="Segoe UI,sans-serif" fill="#A99BD6">z</text><text class="pet-z pet-late" x="${x + 10}" y="${y - 12}" font-size="17" font-weight="800" font-family="Segoe UI,sans-serif" fill="#A99BD6">Z</text>`;
	const angerMark = (x: number, y: number) =>
		`<g transform="translate(${x} ${y})"><path class="pet-tw" d="M-5 -1.5 Q-1.5 -1.5 -1.5 -5 M1.5 -5 Q1.5 -1.5 5 -1.5 M5 1.5 Q1.5 1.5 1.5 5 M-1.5 5 Q-1.5 1.5 -5 1.5" fill="none" stroke="#E5483A" stroke-width="2.2" stroke-linecap="round"/></g>`;
	const sweat = (x: number, y: number) =>
		`<path class="pet-drop" d="M${x} ${y} c4 6 4 10 0 10 c-4 0 -4 -4 0 -10Z" fill="#9ED8F5" stroke="#5FA8CF" stroke-width="1.2" stroke-linejoin="round"/>`;
	const puffed = (inner: string) =>
		mood === "angry"
			? `<g transform="translate(50 55) scale(1.07 1.03) translate(-50 -55)">${inner}</g>`
			: inner;
	/** Marks drawn beside the head, in the body's own coordinates. */
	const marks = () =>
		mood === "happy"
			? star(7, 14, 1, "") + star(94, 8, 0.8, "pet-late") + star(98, 36, 0.6, "pet-later")
			: mood === "angry"
				? angerMark(86, 20)
				: mood === "worried"
					? sweat(84, 22)
					: "";
	const face = cheeks() + eyes() + beak() + (mood === "music" ? headphones() : "");
	const motion =
		mood === "laugh" ? "pet-laugh" : mood === "angry" ? "pet-fume" : mood === "music" ? "pet-bob" : "";

	if (posture === "hang") {
		const arm = (d: string) =>
			`<path d="${d}" fill="none" stroke="${K.line}" stroke-width="10.5" stroke-linecap="round"/><path d="${d}" fill="none" stroke="${K.body}" stroke-width="6" stroke-linecap="round"/>`;
		const hand = (x: number) => `<ellipse cx="${x}" cy="-7" rx="6.2" ry="4.4" ${fill} ${S}/>`;
		const oneArm = mood === "focus";
		const swing =
			mood === "sleep"
				? ""
				: mood === "happy"
					? `<animateTransform attributeName="transform" type="rotate" values="-11 50 6;11 50 6;-11 50 6" dur=".7s" repeatCount="indefinite"/>`
					: `<animateTransform attributeName="transform" type="rotate" values="-5 50 6;5 50 6;-5 50 6" dur="2.6s" repeatCount="indefinite" calcMode="spline" keyTimes="0;.5;1" keySplines=".45 0 .55 1;.45 0 .55 1"/>`;
		const inner =
			arm("M24 46 C15 30 21 10 27 -6") +
			(oneArm ? "" : arm("M76 46 C85 30 79 10 73 -6")) +
			puffed(tuft() + body) +
			face +
			(oneArm ? writingWing + pencil : "") +
			feet +
			hand(27) +
			(oneArm ? "" : hand(73)) +
			marks() +
			(mood === "sleep" ? zs(80, 22) : "");
		return `<svg viewBox="-10 0 120 112" xmlns="http://www.w3.org/2000/svg">${defs}<g>${swing}<g transform="translate(0 14)"><g class="${motion}">${inner}</g></g></g></svg>`;
	}

	const shadow = `<ellipse class="${mood === "happy" ? "pet-shadow-jump" : ""}" cx="50" cy="94" rx="27" ry="3" fill="rgba(0,0,0,.28)"/>`;
	let drawing: string;
	if (mood === "sleep") {
		drawing =
			shadow +
			`<g class="pet-breathe">${tuft(31)}<path d="${LYING}" ${fill} ${S}/>${cheeks(79)}<g transform="translate(0 24)">${eyes()}</g>${beak(22)}<path d="M74 72 Q84 77 76 85" fill="none" ${S}/><path d="M26 72 Q16 77 24 85" fill="none" ${S}/></g>` +
			zs(74, 38);
	} else if (mood === "focus") {
		drawing =
			shadow +
			`<g class="pet-bob">${tuft()}${body}${face}${wingDown(false)}</g>` +
			foot(37) +
			`<g transform="translate(52 82) rotate(-7)"><rect x="0" y="0" width="34" height="12" rx="2.2" fill="#fff" ${S}/><rect x="0" y="0" width="6" height="12" rx="2" fill="${K.pink}" ${S}/><path d="M10 4 h19 M10 8 h14" stroke="#c9b8a4" stroke-width="1.3" stroke-linecap="round"/></g>` +
			pencil +
			writingWing;
	} else {
		const wings =
			mood === "happy"
				? wingUp(false, 0.35) + wingUp(true, 0.35)
				: mood === "idle"
					? wingDown(false) + wingUp(true, 0.7)
					: wingDown(false) + wingDown(true);
		drawing =
			shadow +
			`<g class="${mood === "happy" ? "pet-jump" : motion}">${puffed(tuft() + body)}${face}${wings}${feet}${marks()}</g>`;
	}
	return `<svg viewBox="-10 -24 120 124" xmlns="http://www.w3.org/2000/svg">${defs}${drawing}</svg>`;
}
