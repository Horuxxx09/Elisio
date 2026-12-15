import { useEffect, useMemo, useRef } from "react";
import { motion } from "framer-motion";
import { t } from "../i18n";
import { chickSvg } from "./chickArt";
import { aimPetEyes } from "./usePet";
import { PET_HEIGHT, PET_SIT_LIFT, PET_SIZE, type PetMood, type PetPosture } from "./petState";
import "./pet.css";

interface PetChickProps {
	mood: PetMood;
	posture: PetPosture;
	/** Distance in CSS pixels from the screen centre to the mascot's left edge. */
	left: number;
	/** Where the pupils point right now, or null to look straight ahead. */
	lookRef: { readonly current: { x: number; y: number } | null };
	/** False while it sits inside the pill, which then takes its clicks. */
	clickable: boolean;
	onPoke: () => void;
	/** Called when it finishes moving to a new place. */
	onSettled?: () => void;
}

/** The notch mascot: a little white chick that hangs from, or sits in, the notch. */
export function PetChick({ mood, posture, left, lookRef, clickable, onPoke, onSettled }: PetChickProps) {
	const artRef = useRef<HTMLDivElement>(null);
	const svg = useMemo(() => chickSvg(mood, posture), [mood, posture]);

	// The eyes are part of the markup, which is replaced on every change of
	// mood: the new ones start where the old ones were looking. After that
	// usePet moves them directly, without redrawing anything.
	useEffect(() => {
		aimPetEyes(artRef.current, lookRef.current);
	}, [svg, lookRef]);

	return (
		<motion.div
			className={`pet-chick ${posture}${clickable ? " clickable" : ""}`}
			role="img"
			aria-label={t("notch.pet.label")}
			style={{ width: PET_SIZE, height: PET_HEIGHT }}
			initial={{ opacity: 0, x: left }}
			animate={{ opacity: 1, x: left }}
			exit={{ opacity: 0 }}
			transition={{
				x: { type: "spring", stiffness: 400, damping: 31 },
				opacity: { duration: 0.2 }
			}}
			onAnimationComplete={onSettled}
			onClick={(event) => {
				event.stopPropagation();
				onPoke();
			}}
		>
			<div
				ref={artRef}
				// Sitting, the drawing's headroom goes above the screen edge.
				style={posture === "sit" ? { marginTop: -PET_SIT_LIFT } : undefined}
				dangerouslySetInnerHTML={{ __html: svg }}
			/>
		</motion.div>
	);
}
