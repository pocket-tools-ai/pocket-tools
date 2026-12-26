import { QueryClient, type QueryFilters } from '@tanstack/query-core';

import { type Changed, type WithWhatChanged, events } from '../bindings';
import { keyOf } from './keys';

// The app is always there, and says when anything changes.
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
			await untilRunningReadsEnd(whatChanged);
			await queryClient.invalidateQueries(whatChanged);
		}),
	);
}

// TanStack Query begins no other read of what is being read for the first
// time, or is not on screen, and takes what that read brings as up to date:
// it may be from before the change.
async function untilRunningReadsEnd(whatChanged: QueryFilters) {
	const reading = queryClient
		.getQueryCache()
		.findAll({ ...whatChanged, fetchStatus: 'fetching' })
		.filter(query => query.state.data === undefined || !query.isActive());
	await Promise.allSettled(reading.map(query => query.promise));
}

/** Resolves once what it changed that is on screen has been read again. */
export async function mutate<T>(
	command: Promise<WithWhatChanged<T>>,
): Promise<T> {
	const { value, changed } = await command;
	await readAgain(changed);
	return value;
}

export function refetchOnAppChanges() {
	return events.changed.listen(({ payload }) => readAgain([payload]));
}
