const NETWORK_RETURNS_AFTER_MS = 1000;

const isAppHidden = () => document.visibilityState === 'hidden';

export function watchForAppHidden() {
	let wasHidden = isAppHidden();
	const onChange = () => (wasHidden ||= isAppHidden());
	document.addEventListener('visibilitychange', onChange);
	return {
		wasHidden: () => wasHidden,
		stop: () => document.removeEventListener('visibilitychange', onChange),
	};
}

/** Android takes the network from an app nobody sees, and gives it back a
 * moment after they see it again. */
export async function untilAppHasNetworkAgain() {
	while (isAppHidden())
		await new Promise(resolve =>
			document.addEventListener('visibilitychange', resolve, { once: true }),
		);
	await new Promise(resolve => setTimeout(resolve, NETWORK_RETURNS_AFTER_MS));
}
