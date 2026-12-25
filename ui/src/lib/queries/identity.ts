import { queryOptions } from '@tanstack/svelte-query';

import { commands, events } from '../bindings';
import { queryClient } from './client';
import { keys } from './keys';

export interface Identity {
	toolId: string;
	/** Empty until the person says it. */
	name: string;
	avatarUrl?: string;
}

/** Who the person is; null where there never was an identity tool. */
export const identityQuery = () =>
	queryOptions({
		queryKey: keys.identity,
		// The first screen waits for it to change with nothing showing it, for as
		// long as the person takes.
		gcTime: Infinity,
		queryFn: async (): Promise<Identity | null> => {
			const identity = await commands.identity();
			if (!identity) return null;
			const { toolId, name, avatarJpegBase64 } = identity;
			return {
				toolId,
				name,
				avatarUrl: avatarJpegBase64
					? `data:image/jpeg;base64,${avatarJpegBase64}`
					: undefined,
			};
		},
	});

/** The person changes who they are in the identity tool, as in any other: the
 * app only hears that something was written there. */
export function refetchIdentityWhenItChanges() {
	return events.newOperations.listen(({ payload: { origin } }) => {
		const known = queryClient.getQueryData(identityQuery().queryKey);
		if (known && 'tool' in origin && origin.tool === known.toolId)
			// Also while nothing on screen shows it, as before the launcher does
			// for the first time.
			void queryClient.invalidateQueries({
				queryKey: keys.identity,
				refetchType: 'all',
			});
	});
}

/** Resolves once the person has said who they are, or it can't be known: it
 * is asked again the next time the app opens. */
export function untilIdentityIsFilledIn(): Promise<void> {
	const { queryKey } = identityQuery();
	const isIdentityFilledIn = () => {
		const state = queryClient.getQueryState(queryKey);
		return state?.status === 'error' || state?.data?.name !== '';
	};
	return new Promise(resolve => {
		if (isIdentityFilledIn()) return resolve();
		const stop = queryClient.getQueryCache().subscribe(() => {
			if (!isIdentityFilledIn()) return;
			stop();
			resolve();
		});
	});
}
