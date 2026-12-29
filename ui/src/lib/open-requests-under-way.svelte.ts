// Whether what opened the app, such as the tool it was installed for, is still
// being shown to the person. True from the start, until there is known to be
// nothing.
let underWay = $state(1);
let isStarting = true;

export const areOpenRequestsUnderWay = () => underWay > 0;

export async function whileUnderWay(handling: () => Promise<void>) {
	underWay += 1;
	try {
		await handling();
	} finally {
		underWay -= 1;
		openRequestsAreKnown();
	}
}

/** Also when they could not be known. */
export function openRequestsAreKnown() {
	if (!isStarting) return;
	isStarting = false;
	underWay -= 1;
}
