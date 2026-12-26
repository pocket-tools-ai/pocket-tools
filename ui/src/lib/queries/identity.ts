import { queryOptions } from '@tanstack/svelte-query';

import { type AvatarChange, type Permission, commands } from '../bindings';
import { mutate, queryClient } from './client';
import { keys } from './keys';

const JPEG_DATA_URL = 'data:image/jpeg;base64,';

/** Empty until the person says it; null where there never was an identity
 * tool. */
export const identityNameQuery = () =>
	queryOptions({
		queryKey: keys.identityName,
		// The first screen waits for it to change with nothing showing it, for as
		// long as the person takes.
		gcTime: Infinity,
		queryFn: () => commands.identityName(),
	});

/** A square JPEG, in the address itself. */
export const identityAvatarUrlQuery = () =>
	queryOptions({
		queryKey: keys.identityAvatarUrl,
		queryFn: async () => {
			const jpegBase64 = await commands.identityAvatarJpeg();
			return jpegBase64 && JPEG_DATA_URL + jpegBase64;
		},
	});

/** `chosenAvatarUrl` is null for no picture, and missing to leave it as it
 * was. */
export async function saveIdentity({
	name,
	chosenAvatarUrl,
}: {
	name: string;
	chosenAvatarUrl?: string | null;
}) {
	const avatar: AvatarChange =
		chosenAvatarUrl === undefined
			? { kind: 'leftAsItWas' }
			: chosenAvatarUrl === null
				? { kind: 'removed' }
				: {
						kind: 'replaced',
						jpegBase64: chosenAvatarUrl.slice(JPEG_DATA_URL.length),
					};
	await commands.saveIdentity(name, avatar);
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
	const { queryKey } = identityNameQuery();
	const isIdentityFilledIn = () => {
		const state = queryClient.getQueryState(queryKey);
		return state?.status === 'error' || state?.data !== '';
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
