// What the app explains the first time, and never again: once it has been on
// screen, whatever the person did with it.

const FIRST_STEPS = [
	'makeATool',
	'meetEditor',
	'proposeAChange',
	'openAToolsMenu',
] as const;
export type FirstStep = (typeof FIRST_STEPS)[number];

const storageKey = (step: FirstStep) => `first-step-${step}`;

function wasExplainedBefore(step: FirstStep): boolean {
	try {
		return localStorage.getItem(storageKey(step)) !== null;
	} catch {
		// Nothing could be kept: it is explained again each time it opens.
		return false;
	}
}

const explained = $state(
	Object.fromEntries(
		FIRST_STEPS.map(step => [step, wasExplainedBefore(step)]),
	) as Record<FirstStep, boolean>,
);
let onScreen = $state<FirstStep>();

export const isAnExplanationOnScreen = () => onScreen !== undefined;

export const isExplanationOnScreen = (step: FirstStep) => onScreen === step;

export const isExplained = (step: FirstStep) => explained[step];

/** Only as it comes on screen: it counts as explained from then on. */
export function explainOnce(step: FirstStep) {
	if (explained[step]) return;
	markExplained(step);
	onScreen = step;
}

export function closeExplanation() {
	onScreen = undefined;
}

export function markExplained(step: FirstStep) {
	explained[step] = true;
	try {
		localStorage.setItem(storageKey(step), 'done');
	} catch {
		// As above.
	}
}

export function markAllFirstStepsExplained() {
	closeExplanation();
	FIRST_STEPS.forEach(markExplained);
}

/** As on a phone where the app was never opened. */
export function forgetFirstSteps() {
	closeExplanation();
	for (const step of FIRST_STEPS) {
		explained[step] = false;
		localStorage.removeItem(storageKey(step));
	}
}
