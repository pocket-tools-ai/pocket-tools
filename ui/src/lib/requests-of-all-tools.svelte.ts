import { createQueries, createQuery } from '@tanstack/svelte-query';

import type { ChangeRequestInfo } from './bindings';
import { toolQueries } from './queries/tools';

type RequestsOfOneTool =
	| typeof toolQueries.changeRequestsToAnswer
	| typeof toolQueries.myChangeRequests;

/** Of all the person's tools, newest first: those that wait for them to
 * answer, or those they asked for. */
function requestsOfAllTools(requestsOf: RequestsOfOneTool) {
	const installed = createQuery(() => toolQueries.installed());
	const tools = $derived(
		(installed.data ?? []).filter(tool => !tool.isIdentityTool),
	);
	const ofEachTool = createQueries(() => ({
		queries: tools.map(tool => requestsOf(tool.id)),
	}));
	const all = $derived(
		tools
			.flatMap((tool, i) =>
				(ofEachTool[i]?.data ?? []).map((request: ChangeRequestInfo) => ({
					tool,
					request,
				})),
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

export const requestsToAnswer = () =>
	requestsOfAllTools(toolQueries.changeRequestsToAnswer);

export const myRequests = () =>
	requestsOfAllTools(toolQueries.myChangeRequests);
