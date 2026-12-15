import { useEffect, useState } from "react";
import { Check, Plus, X } from "lucide-react";
import { t, useTranslation } from "../i18n";

const KEY = "bloom-tasks";

interface Task {
	id: number;
	text: string;
	done: boolean;
}

function load(): Task[] {
	try {
		const raw = JSON.parse(localStorage.getItem(KEY) ?? "[]");
		return Array.isArray(raw) ? raw : [];
	} catch {
		return [];
	}
}

export function TasksPanel() {
	useTranslation();
	const [tasks, setTasks] = useState<Task[]>(load);
	const [draft, setDraft] = useState("");

	useEffect(() => {
		localStorage.setItem(KEY, JSON.stringify(tasks));
	}, [tasks]);

	const add = () => {
		const text = draft.trim();
		if (!text) return;
		setTasks((prev) => [...prev, { id: Date.now(), text, done: false }]);
		setDraft("");
	};

	const pending = tasks.filter((x) => !x.done).length;

	return (
		<div className="np-tasks" onClick={(e) => e.stopPropagation()}>
			<div className="np-add-row">
				<input
					className="np-input"
					value={draft}
					placeholder={t("notch.tasks.placeholder")}
					onChange={(e) => setDraft(e.target.value)}
					onKeyDown={(e) => {
						if (e.key === "Enter") add();
					}}
				/>
				<button className="np-icon-btn" onClick={add} aria-label={t("notch.tasks.add")}>
					<Plus size={16} />
				</button>
			</div>
			<div className="np-list">
				{tasks.length === 0 && <div className="np-empty">{t("notch.tasks.empty")}</div>}
				{tasks.map((task) => (
					<div key={task.id} className={`np-task ${task.done ? "done" : ""}`}>
						<button
							className="np-check"
							onClick={() =>
								setTasks((prev) => prev.map((x) => (x.id === task.id ? { ...x, done: !x.done } : x)))
							}
							aria-label={t("notch.tasks.toggle")}
						>
							{task.done && <Check size={11} strokeWidth={3} />}
						</button>
						<span className="np-task-text">{task.text}</span>
						<button
							className="np-x"
							onClick={() => setTasks((prev) => prev.filter((x) => x.id !== task.id))}
							aria-label={t("notch.tasks.remove")}
						>
							<X size={13} />
						</button>
					</div>
				))}
			</div>
			{tasks.some((x) => x.done) && (
				<button className="np-link" onClick={() => setTasks((prev) => prev.filter((x) => !x.done))}>
					{t("notch.tasks.clearDone")} · {pending}
				</button>
			)}
		</div>
	);
}
