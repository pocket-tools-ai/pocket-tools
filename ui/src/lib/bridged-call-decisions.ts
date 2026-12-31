import type { DecisionNeeded } from './bindings';
import type { PermissionAnswer } from './permission-dialog';

export type PermissionsNeeded = Extract<
	DecisionNeeded,
	{ kind: 'permissions' }
>;

interface BridgedCallAnswers {
	/** All those granted from now on, and not only what was said now. Null if
	 * nothing is to be kept. */
	kept: { granted: string[]; denied: string[]; preferred?: string } | null;
	/** Those the call goes to while the tool is open. Null if none was allowed
	 * only this time. */
	targetsForNow: string[] | null;
	/** They left without deciding on all. */
	isLeft: boolean;
}

/** Asks about one tool after another. When only one is to answer, the first
 * allowed is that one, and the rest are not asked about. A call to one tool
 * alone asks about it, and leaves the others as they are. */
export async function decideOneByOne(
	{ permissions, callTargets, targetsToCall }: PermissionsNeeded,
	ask: (toolId: string) => Promise<PermissionAnswer | null>,
): Promise<BridgedCallAnswers> {
	const { targets } = permissions;
	const idsWith = (wanted: 'granted' | null) =>
		targets
			.filter(({ permission }) => permission === wanted)
			.map(({ toolId }) => toolId);
	const undecided = idsWith(null);
	const granted = idsWith('granted');
	// With none undecided, those granted are too many to choose from, or gone.
	const toAsk =
		typeof callTargets === 'object'
			? [callTargets.only]
			: ([undecided, granted].find(ids => ids.length > 0) ??
				targets.map(({ toolId }) => toolId));

	const answers = new Map<string, PermissionAnswer>();
	let isLeft = false;
	for (const toolId of toAsk) {
		const answer = await ask(toolId);
		if (answer === null) {
			isLeft = true;
			break;
		}
		answers.set(toolId, answer);
		if (callTargets === 'one' && answer !== 'refused') break;
	}
	const answered = (wanted: PermissionAnswer) =>
		[...answers].filter(([, said]) => said === wanted).map(([id]) => id);
	const [always, once, refused] = [
		answered('always'),
		answered('once'),
		answered('refused'),
	];

	const stillLet = (ids: string[]) => ids.filter(id => !refused.includes(id));
	const preferred = callTargets === 'one' ? always[0] : undefined;
	// Else they would be asked about on the next call, with this one chosen.
	const notChosen = preferred
		? undecided.filter(toolId => !answers.has(toolId))
		: [];
	return {
		kept:
			always.length + refused.length > 0
				? {
						granted: [...new Set([...stillLet(granted), ...always])],
						denied: [...refused, ...notChosen],
						preferred,
					}
				: null,
		targetsForNow:
			once.length === 0
				? null
				: callTargets !== 'all'
					? once
					: [...stillLet(targetsToCall), ...always, ...once],
		isLeft,
	};
}
