import type { BridgedCallPermissions } from './bindings';
import { m } from './paraglide/messages.js';
import type { InstalledTools } from './queries/tools';

/** The identity tool's function is titled by the app, in the person's
 * language: the tool's files have it in one. */
export function bridgedCallTitle(
	{ title, targets }: Pick<BridgedCallPermissions, 'title' | 'targets'>,
	installed: InstalledTools = [],
): string {
	const isAnsweredByIdentityTool = targets.some(({ toolId }) =>
		installed.some(({ id, isIdentityTool }) => id === toolId && isIdentityTool),
	);
	return isAnsweredByIdentityTool ? m.identity_permission_title() : title;
}
