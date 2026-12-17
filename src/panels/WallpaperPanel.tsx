import { useCallback, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, Film, Globe, ImageIcon, Pause, Play, Plus, PowerOff, Settings2, Trash2, Tv } from "lucide-react";
import { t, useTranslation } from "../i18n";
import { fondoUrl } from "../wallpaper/player";
import type { WallpaperEntry, WallpaperKind, WallpaperProperty, WallpaperStatus } from "../wallpaper/types";
import { readWallpaperSettings, saveWallpaperSetting, WALLPAPER_KEYS } from "../settings/wallpaperSettings";
import { addMenuOptions, sortEntries, statusLabelKey, type AddOption } from "./wallpaperPanelState";
import "./wallpaperPanel.css";

const KIND_ICON: Record<WallpaperKind, ReactNode> = {
	web: <Globe size={20} />,
	video: <Film size={20} />,
	gif: <ImageIcon size={20} />,
	picture: <ImageIcon size={20} />,
	youtube: <Tv size={20} />,
	unsupported: <Globe size={20} />
};

const OPTION_KEY: Record<AddOption, string> = {
	file: "notch.wallpapers.optionFile",
	youtube: "notch.wallpapers.optionYoutube",
	lively: "notch.wallpapers.optionLively"
};

const IDLE: WallpaperStatus = { current: null, paused: false, state: "idle", message: null };

function messageOf(error: unknown): string {
	return typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
}

export function WallpaperPanel() {
	useTranslation();
	const [entries, setEntries] = useState<WallpaperEntry[]>([]);
	const [status, setStatus] = useState<WallpaperStatus>(IDLE);
	const [hasLively, setHasLively] = useState(false);
	const [menuOpen, setMenuOpen] = useState(false);
	const [youtubeDraft, setYoutubeDraft] = useState<string | null>(null);
	const [note, setNote] = useState<string | null>(null);
	const [editing, setEditing] = useState<WallpaperEntry | null>(null);

	const refresh = useCallback(async () => {
		setEntries(await invoke<WallpaperEntry[]>("wallpaper_list"));
	}, []);

	useEffect(() => {
		void refresh();
		void invoke<boolean>("wallpaper_has_lively").then(setHasLively);
		const poll = () => void invoke<WallpaperStatus>("wallpaper_status").then(setStatus);
		poll();
		const timer = window.setInterval(poll, 1500);
		return () => window.clearInterval(timer);
	}, [refresh]);

	const start = async (entry: WallpaperEntry) => {
		setNote(null);
		const settings = readWallpaperSettings();
		try {
			setStatus(await invoke<WallpaperStatus>("wallpaper_start", { id: entry.id, fit: settings.fit, volume: settings.volume }));
			await saveWallpaperSetting(WALLPAPER_KEYS.current, entry.id);
		} catch (error) {
			setNote(messageOf(error));
		}
	};

	const turnOff = async () => {
		await invoke("wallpaper_stop");
		await saveWallpaperSetting(WALLPAPER_KEYS.current, "");
		setStatus(IDLE);
	};

	const togglePause = async () => setStatus(await invoke<WallpaperStatus>("wallpaper_set_paused", { paused: !status.paused }));

	const add = async (option: AddOption) => {
		setMenuOpen(false);
		setNote(null);
		try {
			if (option === "file") {
				const { open } = await import("@tauri-apps/plugin-dialog");
				const picked = await open({
					multiple: false,
					filters: [{ name: t("notch.wallpapers.fileFilter"), extensions: ["mp4", "webm", "mkv", "mov", "gif", "jpg", "jpeg", "png", "webp"] }]
				});
				if (typeof picked === "string") await invoke("wallpaper_add_file", { path: picked });
			} else if (option === "youtube") {
				setYoutubeDraft("");
				return;
			} else {
				const report = await invoke<{ copied: number }>("wallpaper_import_lively");
				setNote(t("notch.wallpapers.imported", { count: report.copied }));
			}
			await refresh();
		} catch (error) {
			setNote(messageOf(error));
		}
	};

	const addYoutube = async () => {
		const url = (youtubeDraft ?? "").trim();
		if (!url) return;
		try {
			await invoke("wallpaper_add_youtube", { url });
			setYoutubeDraft(null);
			await refresh();
		} catch (error) {
			setNote(messageOf(error));
		}
	};

	if (editing) {
		return (
			<PropertiesView
				entry={editing}
				onBack={() => setEditing(null)}
				onRemoved={async () => {
					if (status.current === editing.id) await turnOff();
					setEditing(null);
					await refresh();
				}}
			/>
		);
	}

	const sorted = sortEntries(entries, status.current);
	const label = statusLabelKey(status.state);

	return (
		<div className="np-wallpapers" onClick={(e) => e.stopPropagation()}>
			<div className="wp-toolbar">
				<div className="wp-menu-anchor">
					<button className="np-icon-btn" title={t("notch.wallpapers.addTitle")} aria-label={t("notch.wallpapers.addTitle")} onClick={() => setMenuOpen((v) => !v)}>
						<Plus size={16} />
					</button>
					{menuOpen && (
						<div className="wp-menu">
							{addMenuOptions(hasLively).map((option) => (
								<button key={option} onClick={() => void add(option)}>
									{t(OPTION_KEY[option])}
								</button>
							))}
						</div>
					)}
				</div>
				{status.current && (
					<>
						<button className="np-icon-btn" title={status.paused ? t("notch.wallpapers.resume") : t("notch.wallpapers.pause")} aria-label={status.paused ? t("notch.wallpapers.resume") : t("notch.wallpapers.pause")} onClick={() => void togglePause()}>
							{status.paused ? <Play size={16} /> : <Pause size={16} />}
						</button>
						<button className="np-icon-btn" title={t("notch.wallpapers.turnOff")} aria-label={t("notch.wallpapers.turnOff")} onClick={() => void turnOff()}>
							<PowerOff size={16} />
						</button>
					</>
				)}
				<div className="wp-status">
					{note ?? (label ? `${t(label)}${status.message ? ` ${status.message}` : ""}` : "")}
				</div>
			</div>
			{youtubeDraft !== null && (
				<div className="np-add-row">
					<input
						className="np-input"
						autoFocus
						value={youtubeDraft}
						placeholder={t("notch.wallpapers.youtubePlaceholder")}
						onChange={(e) => setYoutubeDraft(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter") void addYoutube();
							if (e.key === "Escape") setYoutubeDraft(null);
						}}
					/>
					<button className="np-icon-btn" onClick={() => void addYoutube()} aria-label={t("notch.wallpapers.addYoutube")}>
						<Plus size={16} />
					</button>
				</div>
			)}
			{entries.length === 0 ? (
				<div className="np-empty">
					{t("notch.wallpapers.empty")}
					{hasLively && (
						<div>
							<button className="wp-link" onClick={() => void add("lively")}>
								{t(OPTION_KEY.lively)}
							</button>
						</div>
					)}
				</div>
			) : (
				<div className="wp-grid">
					{sorted.map((entry) => (
						<div
							key={entry.id}
							className={`wp-card ${entry.id === status.current ? "active" : ""}`}
							onContextMenu={(e) => {
								e.preventDefault();
								setEditing(entry);
							}}
						>
							<button className="wp-thumb" title={entry.title} onClick={() => void start(entry)}>
								{entry.thumbnail ? <img src={fondoUrl(entry.id, entry.thumbnail)} alt="" draggable={false} /> : KIND_ICON[entry.kind]}
							</button>
							<button className="wp-gear" title={t("notch.wallpapers.properties")} aria-label={t("notch.wallpapers.properties")} onClick={() => setEditing(entry)}>
								<Settings2 size={12} />
							</button>
							<span className="wp-title">{entry.title}</span>
						</div>
					))}
				</div>
			)}
		</div>
	);
}

function PropertiesView({ entry, onBack, onRemoved }: { entry: WallpaperEntry; onBack: () => void; onRemoved: () => void | Promise<void> }) {
	useTranslation();
	const [props, setProps] = useState<WallpaperProperty[] | null>(null);
	const [confirm, setConfirm] = useState(false);
	const [note, setNote] = useState<string | null>(null);

	useEffect(() => {
		void invoke<WallpaperProperty[]>("wallpaper_properties", { id: entry.id })
			.then(setProps)
			.catch(() => setProps([]));
	}, [entry.id]);

	const change = (name: string, value: number | boolean | string) => {
		setProps((list) => list?.map((p) => (p.name === name ? { ...p, value } : p)) ?? null);
		void invoke("wallpaper_set_property", { id: entry.id, name, value });
	};

	const remove = async () => {
		if (!confirm) {
			setConfirm(true);
			return;
		}
		try {
			await invoke("wallpaper_remove", { id: entry.id });
			await onRemoved();
		} catch (error) {
			setNote(messageOf(error));
		}
	};

	return (
		<div className="np-wallpapers" onClick={(e) => e.stopPropagation()}>
			<div className="wp-toolbar">
				<button className="np-icon-btn" onClick={onBack} aria-label={t("notch.wallpapers.back")} title={t("notch.wallpapers.back")}>
					<ArrowLeft size={16} />
				</button>
				<div className="wp-heading" title={entry.title}>{entry.title}</div>
				<button className={`wp-remove ${confirm ? "confirm" : ""}`} onClick={() => void remove()} title={t("notch.wallpapers.remove")}>
					<Trash2 size={13} />
					{confirm ? t("notch.wallpapers.removeConfirm") : null}
				</button>
			</div>
			{note && <div className="wp-status">{note}</div>}
			<div className="wp-props">
				{props === null && <div className="np-empty">…</div>}
				{props?.length === 0 && <div className="np-empty">{t("notch.wallpapers.noProperties")}</div>}
				{props?.map((p) => (
					<PropertyControl key={p.name} prop={p} onChange={(value) => change(p.name, value)} />
				))}
			</div>
		</div>
	);
}

function PropertyControl({ prop, onChange }: { prop: WallpaperProperty; onChange: (value: number | boolean | string) => void }) {
	const { kind } = prop;
	if (kind.type === "label") return <div className="wp-prop-label">{prop.text}</div>;
	return (
		<label className="wp-prop">
			<span>{prop.text || prop.name}</span>
			{kind.type === "slider" && (
				<input type="range" min={kind.min} max={kind.max} step={kind.step || 1} value={Number(prop.value)} onChange={(e) => onChange(Number(e.target.value))} />
			)}
			{kind.type === "checkbox" && <input type="checkbox" checked={Boolean(prop.value)} onChange={(e) => onChange(e.target.checked)} />}
			{kind.type === "color" && <input type="color" value={String(prop.value)} onChange={(e) => onChange(e.target.value)} />}
			{kind.type === "dropdown" && (
				<select value={Number(prop.value)} onChange={(e) => onChange(Number(e.target.value))}>
					{kind.items.map((item, index) => (
						<option key={index} value={index}>{item}</option>
					))}
				</select>
			)}
			{kind.type === "folderDropdown" && (
				<select value={String(prop.value)} onChange={(e) => onChange(e.target.value)}>
					{kind.items.map((item) => (
						<option key={item} value={item}>{item}</option>
					))}
				</select>
			)}
			{kind.type === "textbox" && (
				<input type="text" value={String(prop.value)} onChange={(e) => onChange(e.target.value)} />
			)}
		</label>
	);
}
