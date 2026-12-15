import { useEffect, useState } from "react";
import { Trash2, X } from "lucide-react";
import { t, useTranslation } from "../i18n";
import {
	clearClipboardHistory,
	clipItemKey,
	copyFromHistory,
	getClipboardHistory,
	removeClipboardItem,
	subscribeClipboardHistory
} from "./clipboardHistory";
import type { ClipItem } from "./clipboardHistory";

export function ClipboardPanel() {
	useTranslation();
	const [items, setItems] = useState<ClipItem[]>(getClipboardHistory);
	const [copied, setCopied] = useState<string | null>(null);

	useEffect(() => subscribeClipboardHistory(setItems), []);

	const copy = async (item: ClipItem) => {
		try {
			await copyFromHistory(item);
			setCopied(clipItemKey(item));
			window.setTimeout(() => setCopied(null), 900);
		} catch {
			// The image file is gone: drop the entry.
			removeClipboardItem(item);
		}
	};

	return (
		<div className="np-clip" onClick={(e) => e.stopPropagation()}>
			<div className="np-list">
				{items.length === 0 && <div className="np-empty">{t("notch.clipboard.empty")}</div>}
				{items.map((item) => {
					const key = clipItemKey(item);
					const isCopied = copied === key;
					return (
						<div key={key} className="np-clip-item">
							{item.kind === "text" ? (
								<button className="np-clip-text" title={item.text} onClick={() => copy(item)}>
									{isCopied ? t("notch.clipboard.copied") : item.text}
								</button>
							) : (
								<button
									className="np-clip-image"
									title={t("notch.clipboard.imageTitle", {
										width: item.width,
										height: item.height
									})}
									onClick={() => copy(item)}
								>
									<img src={item.thumb} alt={t("notch.clipboard.image")} draggable={false} />
									<span className="np-clip-image-info">
										{isCopied
											? t("notch.clipboard.copied")
											: `${t("notch.clipboard.image")} · ${item.width}×${item.height}`}
									</span>
								</button>
							)}
							<button
								className="np-x"
								onClick={() => removeClipboardItem(item)}
								aria-label={t("notch.clipboard.remove")}
							>
								<X size={13} />
							</button>
						</div>
					);
				})}
			</div>
			{items.length > 0 && (
				<button className="np-link" onClick={clearClipboardHistory}>
					<Trash2 size={11} /> {t("notch.clipboard.clear")}
				</button>
			)}
		</div>
	);
}
