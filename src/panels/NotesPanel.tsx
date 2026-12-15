import { useEffect, useRef, useState } from "react";
import { t, useTranslation } from "../i18n";

const KEY = "bloom-notes";

export function NotesPanel() {
	useTranslation();
	const [text, setText] = useState(() => localStorage.getItem(KEY) ?? "");
	const timer = useRef<number | undefined>(undefined);

	useEffect(() => {
		window.clearTimeout(timer.current);
		timer.current = window.setTimeout(() => localStorage.setItem(KEY, text), 300);
		return () => window.clearTimeout(timer.current);
	}, [text]);

	return (
		<div className="np-notes" onClick={(e) => e.stopPropagation()}>
			<textarea
				className="np-textarea"
				value={text}
				placeholder={t("notch.notes.placeholder")}
				spellCheck={false}
				onChange={(e) => setText(e.target.value)}
			/>
		</div>
	);
}
