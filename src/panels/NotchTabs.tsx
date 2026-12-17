import { Calendar, ClipboardList, Cpu, Image, Music, NotebookPen, Search, Settings, SlidersHorizontal, Smartphone, ListChecks } from "lucide-react";
import type { ReactNode } from "react";
import { t, useTranslation } from "../i18n";

export type TabId =
	| "music"
	| "search"
	| "notes"
	| "tasks"
	| "clipboard"
	| "wallpapers"
	| "calendar"
	| "command-center"
	| "system"
	| "devices"
	| "settings";

export const TAB_BAR_HEIGHT = 34;
export const TAB_MIN_WIDTH = 360;

const ICONS: Record<TabId, ReactNode> = {
	music: <Music size={16} />,
	search: <Search size={16} />,
	notes: <NotebookPen size={16} />,
	tasks: <ListChecks size={16} />,
	clipboard: <ClipboardList size={16} />,
	wallpapers: <Image size={16} />,
	calendar: <Calendar size={16} />,
	"command-center": <SlidersHorizontal size={16} />,
	system: <Cpu size={16} />,
	devices: <Smartphone size={16} />,
	settings: <Settings size={16} />
};

const LABEL_KEYS: Record<TabId, string> = {
	music: "notch.tabs.music",
	search: "notch.tabs.search",
	notes: "notch.tabs.notes",
	tasks: "notch.tabs.tasks",
	clipboard: "notch.tabs.clipboard",
	wallpapers: "notch.tabs.wallpapers",
	calendar: "notch.tabs.calendar",
	"command-center": "notch.tabs.controls",
	system: "notch.tabs.system",
	devices: "notch.tabs.devices",
	settings: "notch.tabs.settings"
};

export function NotchTabs({
	tabs,
	active,
	onSelect,
	overlay
}: {
	overlay?: boolean;
	tabs: TabId[];
	active: string;
	onSelect: (id: TabId) => void;
}) {
	useTranslation();
	return (
		<div className={`notch-tabs ${overlay ? "overlay" : ""}`} onClick={(e) => e.stopPropagation()}>
			{tabs.map((id) => (
				<button
					key={id}
					className={`notch-tab ${id === active ? "active" : ""}`}
					title={t(LABEL_KEYS[id])}
					aria-label={t(LABEL_KEYS[id])}
					onClick={() => onSelect(id)}
				>
					{ICONS[id]}
					{id === active && <span className="notch-tab-dot" />}
				</button>
			))}
		</div>
	);
}

