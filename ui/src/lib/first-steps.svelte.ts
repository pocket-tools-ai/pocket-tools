// What the app explains once, each until the person has done it.

const FIRST_STEPS = ['makeATool', 'meetEditor', 'openAToolsMenu'] as const;
export type FirstStep = (typeof FIRST_STEPS)[number];

const storageKey = (step: FirstStep) => `first-step-${step}`;

function wasDone(step: FirstStep): boolean {
	try {
		return localStorage.getItem(storageKey(step)) !== null;
	} catch {
		// Nothing could be kept: it is explained again each time.
		return false;
	}
}

const done = $state(
	Object.fromEntries(FIRST_STEPS.map(step => [step, wasDone(step)])) as Record<
		FirstStep,
		boolean
	>,
);

export const isFirstStepDone = (step: FirstStep) => done[step];

export function markFirstStepDone(step: FirstStep) {
	if (done[step]) return;
	done[step] = true;
	try {
		localStorage.setItem(storageKey(step), 'done');
	} catch {
		// As above.
	}
}

export function markAllFirstStepsDone() {
	FIRST_STEPS.forEach(markFirstStepDone);
}

/** As on a phone where the app was never opened. */
export function forgetFirstSteps() {
	for (const step of FIRST_STEPS) {
		done[step] = false;
		localStorage.removeItem(storageKey(step));
	}
}
