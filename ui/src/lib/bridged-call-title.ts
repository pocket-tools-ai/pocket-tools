import type { BridgedCallPermissions } from './bindings';
import { m } from './paraglide/messages.js';
import type { InstalledTools } from './queries/tools';

/** The identity tool's files have its title in one language only. */
export function bridgedCallTitle(
	{ title, targets }: Pick<BridgedCallPermissions, 'title' | 'targets'>,
	installed: InstalledTools = [],
): string {
	const isAnsweredByIdentityTool = targets.some(({ toolId }) =>
		installed.some(({ id, isIdentityTool }) => id === toolId && isIdentityTool),
	);
	return isAnsweredByIdentityTool ? m.identity_permission_title() : title;
}

/** The tools the person lets answer the call, as a line under its title. */
export function namesOfGranted(
	{ targets }: Pick<BridgedCallPermissions, 'targets'>,
	installed: InstalledTools = [],
): string {
	const names = targets
		.filter(({ permission }) => permission === 'granted')
		.map(({ toolId }) => installed.find(({ id }) => id === toolId)?.name);
	return names.join(', ') || m.bridged_calls_nobody();
}
