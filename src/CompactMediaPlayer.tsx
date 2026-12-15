import { useState, useEffect, useCallback, useRef } from "react";
import { motion, AnimatePresence, useAnimation } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import {
	PlayIcon,
	PauseIcon,
	SkipBackIcon,
	SkipForwardIcon,
	MusicNoteIcon,
	SpeakerIcon
} from "./icons";
import { t, useTranslation } from "./i18n";

interface MediaInfo {
	title: string;
	artist: string;
	is_playing: boolean;
	has_media: boolean;
	artwork?: string[];
	position_ms?: number;
	duration_ms?: number;
	seek_enabled?: boolean;
	position_updated_at?: number;
}

interface CompactMediaPlayerProps {
	mediaInfo: MediaInfo;
	albumArtUrl: string | null;
	albumArtKey: number;
	isPlaying: boolean;
	volume: number;
	onTogglePlayPause: () => void;
	onVolumeChange: (vol: number) => void;
	prevFront: ReturnType<typeof useAnimation>;
	prevBack: ReturnType<typeof useAnimation>;
	nextFront: ReturnType<typeof useAnimation>;
	nextBack: ReturnType<typeof useAnimation>;
	onAnimatePrev: () => void;
	onAnimateNext: () => void;
	onLayoutChange: (layout: "classic" | "compact") => void;
	onLyricsVisibleChange?: (visible: boolean) => void;
}

const MARQUEE_SPEED = 30;
const MARQUEE_MIN_DURATION = 5;

function TitleMarquee({ title }: { title: string }) {
	const textRef = useRef<HTMLSpanElement>(null);
	const containerRef = useRef<HTMLDivElement>(null);
	const [isOverflowing, setIsOverflowing] = useState(false);
	const [scrollDistance, setScrollDistance] = useState(0);
	const [scrollDuration, setScrollDuration] = useState(8);

	useEffect(() => {
		const check = () => {
			if (textRef.current && containerRef.current) {
				const textWidth = textRef.current.scrollWidth;
				const containerWidth = containerRef.current.clientWidth;
				const overflow = textWidth > containerWidth;
				setIsOverflowing(overflow);
				if (overflow) {
					const distance = textWidth - containerWidth;
					setScrollDistance(distance);
					setScrollDuration(Math.max(distance / MARQUEE_SPEED, MARQUEE_MIN_DURATION));
				}
			}
		};
		check();
		const observer = new ResizeObserver(check);
		if (containerRef.current) observer.observe(containerRef.current);
		return () => observer.disconnect();
	}, [title]);

	return (
		<div ref={containerRef} className="cmp-marquee-wrap">
			<span
				ref={textRef}
				className={`cmp-title ${isOverflowing ? "cmp-marquee" : ""}`}
				style={
					{
						"--scroll-distance": isOverflowing ? `-${scrollDistance}px` : undefined,
						"--scroll-duration": `${scrollDuration}s`
					} as React.CSSProperties
				}
			>
				{title}
			</span>
		</div>
	);
}

function formatTime(ms: number): string {
	if (ms <= 0) return "0:00";
	const totalSeconds = Math.floor(ms / 1000);
	const minutes = Math.floor(totalSeconds / 60);
	const seconds = totalSeconds % 60;
	return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

function formatRemaining(elapsed: number, duration: number): string {
	const remaining = Math.max(0, duration - elapsed);
	const totalSeconds = Math.floor(remaining / 1000);
	const minutes = Math.floor(totalSeconds / 60);
	const seconds = totalSeconds % 60;
	return `-${minutes}:${seconds.toString().padStart(2, "0")}`;
}

// ---- Synced lyrics (lrclib.net) ----
interface LyricLine {
	time: number;
	text: string;
}

const lyricsCache = new Map<string, LyricLine[] | null>();

function parseLrc(lrc: string): LyricLine[] {
	const lines: LyricLine[] = [];
	for (const raw of lrc.split(/\r?\n/)) {
		const m = raw.match(/^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/);
		if (!m) continue;
		lines.push({ time: (Number(m[1]) * 60 + Number(m[2])) * 1000, text: m[3].trim() });
	}
	return lines.sort((a, b) => a.time - b.time);
}

function useLyrics(title: string, artist: string, durationMs: number): LyricLine[] | null {
	const [lines, setLines] = useState<LyricLine[] | null>(null);
	useEffect(() => {
		if (!title) {
			setLines(null);
			return;
		}
		const key = `${artist}|${title}`;
		if (lyricsCache.has(key)) {
			setLines(lyricsCache.get(key) ?? null);
			return;
		}
		setLines(null);
		const ctrl = new AbortController();
		const params = new URLSearchParams({ track_name: title, artist_name: artist });
		if (durationMs > 0) params.set("duration", String(Math.round(durationMs / 1000)));
		fetch(`https://lrclib.net/api/get?${params}`, { signal: ctrl.signal })
			.then((r) => (r.ok ? r.json() : null))
			.then((j) => {
				const parsed = j?.syncedLyrics ? parseLrc(j.syncedLyrics) : null;
				const result = parsed && parsed.length > 0 ? parsed : null;
				lyricsCache.set(key, result);
				setLines(result);
			})
			.catch(() => {});
		return () => ctrl.abort();
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [title, artist]);
	return lines;
}

// ---- Wavy progress bar ----
const WAVE_PERIOD = 14;
const WAVE_AMP = 3;

function WavyProgress({
	percent,
	animate,
	seekable,
	max,
	value,
	onSeekStart,
	onSeekChange,
	onSeekEnd
}: {
	percent: number;
	animate: boolean;
	seekable: boolean;
	max: number;
	value: number;
	onSeekStart: () => void;
	onSeekChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
	onSeekEnd: () => void;
}) {
	const wrapRef = useRef<HTMLDivElement>(null);
	const [width, setWidth] = useState(240);
	useEffect(() => {
		const el = wrapRef.current;
		if (!el) return;
		const update = () => setWidth(el.clientWidth || 240);
		update();
		const ro = new ResizeObserver(update);
		ro.observe(el);
		return () => ro.disconnect();
	}, []);

	const h = 14;
	const mid = h / 2;
	const playedW = Math.max(0, Math.min(width, (width * percent) / 100));
	// One long sine path, wider than the bar so it can slide one period for a seamless loop.
	const wavePath = (() => {
		let d = `M 0 ${mid}`;
		const total = width + WAVE_PERIOD * 2;
		for (let x = 0; x <= total; x += 1) {
			d += ` L ${x} ${(mid + Math.sin((x / WAVE_PERIOD) * Math.PI * 2) * WAVE_AMP).toFixed(2)}`;
		}
		return d;
	})();

	return (
		<div ref={wrapRef} className="cmp-wave">
			<svg width={width} height={h} viewBox={`0 0 ${width} ${h}`}>
				<defs>
					<clipPath id="cmp-wave-clip">
						<rect x={0} y={0} width={playedW} height={h} />
					</clipPath>
				</defs>
				<line x1={playedW} y1={mid} x2={width} y2={mid} className="cmp-wave-rest" />
				<g clipPath="url(#cmp-wave-clip)">
					<path
						d={wavePath}
						className={`cmp-wave-path ${animate ? "cmp-wave-moving" : ""}`}
						style={{ ["--wave-period" as string]: `-${WAVE_PERIOD}px` }}
					/>
				</g>
				<rect x={playedW - 1.5} y={1} width={3} height={h - 2} rx={1.5} className="cmp-wave-thumb" />
			</svg>
			{seekable && (
				<input
					type="range"
					className="cmp-seek"
					min={0}
					max={max}
					step={100}
					value={value}
					onMouseDown={onSeekStart}
					onTouchStart={onSeekStart}
					onChange={onSeekChange}
					onMouseUp={onSeekEnd}
					onTouchEnd={onSeekEnd}
					onClick={(e) => e.stopPropagation()}
				/>
			)}
		</div>
	);
}

export function CompactMediaPlayer({
	mediaInfo,
	albumArtUrl,
	albumArtKey,
	isPlaying,
	volume,
	onTogglePlayPause,
	onVolumeChange,
	prevFront,
	prevBack,
	nextFront,
	nextBack,
	onAnimatePrev,
	onAnimateNext,
	onLayoutChange,
	onLyricsVisibleChange
}: CompactMediaPlayerProps) {
	useTranslation();

	const positionMs = mediaInfo.position_ms ?? 0;
	const durationMs = mediaInfo.duration_ms ?? 0;
	const seekEnabled = mediaInfo.seek_enabled ?? false;
	const positionUpdatedAt = mediaInfo.position_updated_at ?? 0;

	// Single source of truth: last known backend position + when it was received
	const backendPosRef = useRef(positionMs);
	const backendTimeRef = useRef(positionUpdatedAt || Date.now());
	const isSeekingRef = useRef(false);

	// Update refs when backend sends new position (ignore during seek)
	useEffect(() => {
		if (!isSeekingRef.current) {
			backendPosRef.current = positionMs;
			backendTimeRef.current = positionUpdatedAt || Date.now();
		}
	}, [positionMs, positionUpdatedAt]);

	// displayPosition is the live, extrapolated position
	const [displayPosition, setDisplayPosition] = useState(() => {
		const elapsed = Date.now() - (positionUpdatedAt || Date.now());
		return Math.min(positionMs + (isPlaying ? elapsed : 0), durationMs || Infinity);
	});

	// Tick: extrapolate position every 250ms
	useEffect(() => {
		const tick = () => {
			if (isSeekingRef.current) return; // don't update during seek
			const elapsed = isPlaying ? Date.now() - backendTimeRef.current : 0;
			const pos = Math.min(backendPosRef.current + elapsed, durationMs || Infinity);
			setDisplayPosition(pos);
		};
		tick();
		const interval = setInterval(tick, 250);
		return () => clearInterval(interval);
	}, [isPlaying, durationMs]);

	// Seek handlers
	const handleSeekStart = useCallback(() => {
		isSeekingRef.current = true;
	}, []);

	const handleSeekChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
		setDisplayPosition(Number(e.target.value));
	}, []);

	const handleSeekEnd = useCallback(() => {
		const seekPos = displayPosition;
		isSeekingRef.current = false;
		// Update backend refs to the seek position so extrapolation continues from there
		backendPosRef.current = seekPos;
		backendTimeRef.current = Date.now();
		invoke("media_seek", { positionMs: seekPos }).catch(() => {});
	}, [displayPosition]);

	const progressPercent = durationMs > 0 ? (displayPosition / durationMs) * 100 : 0;

	const lyrics = useLyrics(mediaInfo.title, mediaInfo.artist, durationMs);
	const lyricIndex = lyrics
		? lyrics.reduce((acc, l, idx) => (l.time <= displayPosition + 300 ? idx : acc), -1)
		: -1;
	const currentLyric = lyrics && lyricIndex >= 0 ? lyrics[lyricIndex].text : "";
	const nextLyric = lyrics && lyricIndex + 1 < lyrics.length ? lyrics[lyricIndex + 1].text : "";
	const lyricsVisible = !!lyrics;
	useEffect(() => {
		onLyricsVisibleChange?.(lyricsVisible);
		return () => onLyricsVisibleChange?.(false);
	}, [lyricsVisible, onLyricsVisibleChange]);

	return (
		<div className="cmp">
			{/* Row 1: art + title/artist + transport controls */}
			<div className="cmp-row cmp-row-info">
				<div
					className="cmp-art-wrap"
					onClick={(e) => {
						e.stopPropagation();
						onLayoutChange("classic");
					}}
				>
					<div className="cmp-art">
						<AnimatePresence mode="wait" initial={false}>
							{albumArtUrl ? (
								<motion.img
									key={`art-${albumArtKey}`}
									src={albumArtUrl}
									alt={t("notch.music.artAlt")}
									draggable={false}
									initial={{ rotateY: 90, opacity: 0 }}
									animate={{ rotateY: 0, opacity: 1 }}
									exit={{ rotateY: -90, opacity: 0 }}
									transition={{ duration: 0.3, ease: "easeInOut" }}
								/>
							) : (
								<motion.div
									key="placeholder"
									className="cmp-art-placeholder"
									initial={{ rotateY: 90, opacity: 0 }}
									animate={{ rotateY: 0, opacity: 1 }}
									exit={{ rotateY: -90, opacity: 0 }}
									transition={{ duration: 0.3, ease: "easeInOut" }}
								>
									<MusicNoteIcon size={22} />
								</motion.div>
							)}
						</AnimatePresence>
					</div>
					<span className="cmp-art-badge">
						<MusicNoteIcon size={12} />
					</span>
				</div>

				<div className="cmp-track">
					<TitleMarquee title={mediaInfo.title} />
					<span className="cmp-artist">{mediaInfo.artist}</span>
				</div>

				<div className="cmp-right">
					<div className="cmp-main-controls">
						<motion.button
							className="cmp-btn"
							onClick={(e) => {
								e.stopPropagation();
								onAnimatePrev();
							}}
							whileTap={{ scale: 0.9 }}
						>
							<div className="cmp-slide-wrap">
								<motion.div animate={prevBack} className="cmp-slide-layer">
									<SkipBackIcon size={26} />
								</motion.div>
								<motion.div animate={prevFront} className="cmp-slide-layer">
									<SkipBackIcon size={26} />
								</motion.div>
							</div>
						</motion.button>

						<motion.button
							className="cmp-btn cmp-play"
							onClick={(e) => {
								e.stopPropagation();
								onTogglePlayPause();
							}}
							whileTap={{ scale: 0.95 }}
						>
							<AnimatePresence mode="wait" initial={false}>
								<motion.div
									key={isPlaying ? "pause" : "play"}
									initial={{ opacity: 0, scale: 0.7 }}
									animate={{ opacity: 1, scale: 1 }}
									exit={{ opacity: 0, scale: 0.7 }}
									transition={{ duration: 0.12 }}
									style={{ display: "flex", alignItems: "center", justifyContent: "center" }}
								>
									{isPlaying ? <PauseIcon size={28} /> : <PlayIcon size={28} />}
								</motion.div>
							</AnimatePresence>
						</motion.button>

						<motion.button
							className="cmp-btn"
							onClick={(e) => {
								e.stopPropagation();
								onAnimateNext();
							}}
							whileTap={{ scale: 0.9 }}
						>
							<div className="cmp-slide-wrap">
								<motion.div animate={nextBack} className="cmp-slide-layer">
									<SkipForwardIcon size={26} />
								</motion.div>
								<motion.div animate={nextFront} className="cmp-slide-layer">
									<SkipForwardIcon size={26} />
								</motion.div>
							</div>
						</motion.button>
					</div>

					<div className="cmp-volume-row">
						<motion.button
							className="cmp-vol-btn"
							onClick={(e) => {
								e.stopPropagation();
								invoke("open_sound_settings").catch(() => {});
							}}
							whileTap={{ scale: 0.9 }}
							title={t("notch.music.audioOutput")}
						>
							<SpeakerIcon size={14} muted={volume === 0} />
						</motion.button>
						<div className="cmp-volume-track" title={t("notch.music.volume")}>
							<div className="cmp-volume-fill" style={{ width: `${volume * 100}%` }} />
							<div className="cmp-volume-knob" style={{ left: `${volume * 100}%` }} />
							<input
								type="range"
								className="cmp-volume-slider"
								min={0}
								max={1}
								step={0.01}
								value={volume}
								onChange={(e) => onVolumeChange(parseFloat(e.target.value))}
								onClick={(e) => e.stopPropagation()}
							/>
						</div>
					</div>
				</div>
			</div>

			{/* Row 2: wavy progress bar with times below */}
			{durationMs > 0 && (
				<div className="cmp-progress-block">
					<WavyProgress
						percent={progressPercent}
						animate={isPlaying}
						seekable={seekEnabled}
						max={durationMs}
						value={displayPosition}
						onSeekStart={handleSeekStart}
						onSeekChange={handleSeekChange}
						onSeekEnd={handleSeekEnd}
					/>
					<div className="cmp-times">
						<span className="cmp-time">{formatTime(displayPosition)}</span>
						<span className="cmp-time">{formatRemaining(displayPosition, durationMs)}</span>
					</div>
				</div>
			)}

			{/* Row 3: synced lyrics */}
			{lyricsVisible && (
				<div className="cmp-lyrics">
					<AnimatePresence mode="wait" initial={false}>
						<motion.div
							key={lyricIndex}
							className="cmp-lyric-current"
							initial={{ opacity: 0, y: 6 }}
							animate={{ opacity: 1, y: 0 }}
							exit={{ opacity: 0, y: -6 }}
							transition={{ duration: 0.18 }}
						>
							{currentLyric || "♪"}
						</motion.div>
					</AnimatePresence>
					<div className="cmp-lyric-next">{nextLyric}</div>
				</div>
			)}
		</div>
	);
}
