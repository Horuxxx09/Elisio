import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Battery, Maximize, Power, Volume2 } from "lucide-react";
import { SettingRow } from "./SettingRow";
import { t, useTranslation } from "../i18n";
import type { Fit } from "../wallpaper/types";
import { readWallpaperSettings, saveWallpaperSetting, WALLPAPER_KEYS } from "./wallpaperSettings";

export function WallpaperTab() {
	useTranslation();
	const [settings, setSettings] = useState(readWallpaperSettings);

	const toggleAutostart = () => {
		const autostart = !settings.autostart;
		setSettings({ ...settings, autostart });
		void saveWallpaperSetting(WALLPAPER_KEYS.autostart, String(autostart));
	};

	const changeVolume = (volume: number) => {
		setSettings({ ...settings, volume });
		void saveWallpaperSetting(WALLPAPER_KEYS.volume, String(volume));
		void invoke("wallpaper_set_options", { volume });
	};

	const changeFit = (fit: Fit) => {
		setSettings({ ...settings, fit });
		void saveWallpaperSetting(WALLPAPER_KEYS.fit, fit);
		void invoke("wallpaper_set_options", { fit });
	};

	const togglePauseOnBattery = () => {
		const pauseOnBattery = !settings.pauseOnBattery;
		setSettings({ ...settings, pauseOnBattery });
		void saveWallpaperSetting(WALLPAPER_KEYS.pauseOnBattery, String(pauseOnBattery));
		void invoke("wallpaper_set_options", { pauseOnBattery });
	};

	return (
		<>
			<div className="setting-group-label">{t("settings.wallpaper.group")}</div>
			<div className="setting-group">
				<SettingRow icon={Power} label={t("settings.wallpaper.autostart")} desc={t("settings.wallpaper.autostartDesc")}>
					<label className="toggle-switch">
						<input type="checkbox" checked={settings.autostart} onChange={toggleAutostart} />
						<span className="slider"></span>
					</label>
				</SettingRow>
				<SettingRow icon={Volume2} label={t("settings.wallpaper.volume")} desc={t("settings.wallpaper.volumeDesc")}>
					<input
						type="range"
						min="0"
						max="100"
						step="5"
						value={settings.volume}
						onChange={(e) => changeVolume(Number(e.target.value))}
						className="settings-slider"
					/>
				</SettingRow>
				<SettingRow icon={Maximize} label={t("settings.wallpaper.fit")} desc={t("settings.wallpaper.fitDesc")}>
					<select className="settings-select" value={settings.fit} onChange={(e) => changeFit(e.target.value as Fit)}>
						<option value="fill">{t("settings.wallpaper.fitFill")}</option>
						<option value="fit">{t("settings.wallpaper.fitFit")}</option>
						<option value="stretch">{t("settings.wallpaper.fitStretch")}</option>
					</select>
				</SettingRow>
				<SettingRow icon={Battery} label={t("settings.wallpaper.pauseBattery")} desc={t("settings.wallpaper.pauseBatteryDesc")} divider={false}>
					<label className="toggle-switch">
						<input type="checkbox" checked={settings.pauseOnBattery} onChange={togglePauseOnBattery} />
						<span className="slider"></span>
					</label>
				</SettingRow>
			</div>
		</>
	);
}
