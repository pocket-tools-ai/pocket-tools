import { queryOptions } from '@tanstack/svelte-query';

import { type Permission, commands } from '../bindings';
import { mutate, queryClient } from './client';
import { keys } from './keys';

const JPEG_DATA_URL = 'data:image/jpeg;base64,';

export interface Identity {
	/** Empty until the person says it. */
	name: string;
	/** A square JPEG, in the address itself. */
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
			const { name, avatarJpegBase64 } = identity;
			return {
				name,
				avatarUrl: avatarJpegBase64
					? JPEG_DATA_URL + avatarJpegBase64
					: undefined,
			};
		},
	});

export async function saveIdentity({ name, avatarUrl }: Identity) {
	const avatarJpegBase64 = avatarUrl?.slice(JPEG_DATA_URL.length) ?? null;
	await commands.saveIdentity({ name, avatarJpegBase64 });
	await queryClient.invalidateQueries({
		queryKey: keys.identity,
		// Also while nothing on screen shows it, as before the launcher does for
		// the first time.
		refetchType: 'all',
	});
}

export const identityPermissionsQuery = () =>
	queryOptions({
		queryKey: keys.identityPermissions,
		queryFn: () => commands.identityPermissions(),
		// A tool can ask at any time.
		staleTime: 0,
	});

export async function saveIdentityPermission(
	toolId: string,
	permission: Permission,
) {
	await mutate(commands.setIdentityPermission(toolId, permission));
	await queryClient.invalidateQueries({ queryKey: keys.identityPermissions });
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
