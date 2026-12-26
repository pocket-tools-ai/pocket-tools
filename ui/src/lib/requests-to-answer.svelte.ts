import { createQueries, createQuery } from '@tanstack/svelte-query';

import { toolQueries } from './queries/tools';

/** The change requests waiting on the person, of all their tools,
 * newest first. */
export function requestsToAnswer() {
	const installed = createQuery(() => toolQueries.installed());
	// Only the tools they made have any: the others answer with none, as
	// their tiles' badges ask too.
	const tools = $derived(
		(installed.data ?? []).filter(tool => !tool.isIdentityTool),
	);
	const ofEachTool = createQueries(() => ({
		queries: tools.map(tool => toolQueries.changeRequestsToAnswer(tool.id)),
	}));
	const all = $derived(
		tools
			.flatMap((tool, i) =>
				(ofEachTool[i]?.data ?? []).map(request => ({ tool, request })),
			)
			.sort((a, b) => b.request.timestamp - a.request.timestamp),
	);
	const isPending = $derived(
		installed.isPending || ofEachTool.some(query => query.isPending),
	);
	return {
		get all() {
			return all;
		},
		get isPending() {
			return isPending;
		},
	};
}
