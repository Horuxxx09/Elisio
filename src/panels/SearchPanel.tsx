import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Search } from "lucide-react";
import { t, useTranslation } from "../i18n";

interface AppEntry {
	name: string;
	path: string;
}

const norm = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

export function SearchPanel() {
	useTranslation();
	const [apps, setApps] = useState<AppEntry[]>([]);
	const [query, setQuery] = useState("");
	const [sel, setSel] = useState(0);
	const input = useRef<HTMLInputElement>(null);

	useEffect(() => {
		invoke<AppEntry[]>("get_installed_apps")
			.then((list) => setApps(list))
			.catch(() => {});
		const id = window.setTimeout(() => input.current?.focus(), 150);
		return () => window.clearTimeout(id);
	}, []);

	const results = useMemo(() => {
		const q = norm(query.trim());
		if (!q) return [];
		return apps
			.filter((a) => norm(a.name).includes(q))
			.sort((a, b) => Number(norm(b.name).startsWith(q)) - Number(norm(a.name).startsWith(q)))
			.slice(0, 5);
	}, [apps, query]);

	const launch = (a: AppEntry) => {
		invoke("launch_new_instance", { appPath: a.path, appName: a.name }).catch(() => {});
		setQuery("");
	};

	return (
		<div className="np-search" onClick={(e) => e.stopPropagation()}>
			<div className="np-add-row">
				<Search size={15} className="np-search-icon" />
				<input
					ref={input}
					className="np-input"
					value={query}
					placeholder={t("notch.search.placeholder")}
					onChange={(e) => {
						setQuery(e.target.value);
						setSel(0);
					}}
					onKeyDown={(e) => {
						if (e.key === "ArrowDown") setSel((s) => Math.min(s + 1, results.length - 1));
						else if (e.key === "ArrowUp") setSel((s) => Math.max(s - 1, 0));
						else if (e.key === "Enter" && results[sel]) launch(results[sel]);
					}}
				/>
			</div>
			<div className="np-list">
				{query && results.length === 0 && <div className="np-empty">{t("notch.search.none")}</div>}
				{results.map((a, i) => (
					<button
						key={a.path}
						className={`np-result ${i === sel ? "sel" : ""}`}
						onMouseEnter={() => setSel(i)}
						onClick={() => launch(a)}
					>
						{a.name}
					</button>
				))}
			</div>
		</div>
	);
}
