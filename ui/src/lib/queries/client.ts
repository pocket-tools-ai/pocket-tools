// What the interface shows of the app's data is read through one cache,
// and read again only when the app says it changed: a command's answer
// says what it changed, and the app tells of every other change as it
// happens.
import { QueryClient, type QueryFilters } from '@tanstack/query-core';

import { type Changed, type WithWhatChanged, events } from '../bindings';
import { keyOf } from './keys';

// The app is no server: it is always there, and nothing changes behind its
// back.
export const queryClient = new QueryClient({
	defaultOptions: {
		queries: {
			staleTime: Infinity,
			refetchOnWindowFocus: false,
			refetchOnReconnect: false,
			retry: false,
			networkMode: 'always',
		},
		mutations: { retry: false, networkMode: 'always' },
	},
});

function readAgain(changed: Changed[]) {
	return Promise.all(
		changed.map(async change => {
			const whatChanged = { queryKey: keyOf(change) };
			await untilReadsThatGoOnEnd(whatChanged);
			await queryClient.invalidateQueries(whatChanged);
		}),
	);
}

// TanStack Query begins no other read of what is being read for the first
// time, or is not on screen, and takes what that read brings as up to date:
// it may be from before the change.
async function untilReadsThatGoOnEnd(whatChanged: QueryFilters) {
	const reading = queryClient
		.getQueryCache()
		.findAll({ ...whatChanged, fetchStatus: 'fetching' })
		.filter(query => query.state.data === undefined || !query.isActive());
	await Promise.allSettled(reading.map(query => query.promise));
}

/** Resolves with what the command gives once what it changed that is on
 * screen has been read again. */
export async function mutate<T>(
	command: Promise<WithWhatChanged<T>>,
): Promise<T> {
	const { value, changed } = await command;
	await readAgain(changed);
	return value;
}

export function readAgainAsTheAppChanges() {
	return events.changed.listen(({ payload }) => readAgain([payload]));
}
