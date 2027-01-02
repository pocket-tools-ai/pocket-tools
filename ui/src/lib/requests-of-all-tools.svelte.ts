import {
	type CreateQueryOptions,
	createQueries,
	createQuery,
} from '@tanstack/svelte-query';

import { toolQueries } from './queries/tools';

type RequestsOfOneTool<Request, Key extends readonly unknown[]> = (
	toolId: string,
) => CreateQueryOptions<Request[], Error, Request[], Key>;

/** Of all the person's tools, newest first: those that wait for them to
 * answer, or those they asked for. */
function requestsOfAllTools<
	Request extends { timestamp: number },
	Key extends readonly unknown[],
>(requestsOf: RequestsOfOneTool<Request, Key>) {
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
				((ofEachTool[i]?.data ?? []) as Request[]).map(request => ({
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

export const authorRequests = () =>
	requestsOfAllTools(toolQueries.authorRequests);

export const myRequests = () =>
	requestsOfAllTools(toolQueries.myChangeRequests);
