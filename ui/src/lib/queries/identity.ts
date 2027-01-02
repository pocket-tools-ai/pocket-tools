import { queryOptions } from '@tanstack/svelte-query';

import { type AvatarChange, commands } from '../bindings';
import { queryClient } from './client';
import { keys } from './keys';

const JPEG_DATA_URL = 'data:image/jpeg;base64,';

export const jpegUrl = (base64: string | null) =>
	base64 && JPEG_DATA_URL + base64;

/** As the identity tool's rules have it. */
export const NAME_MAX_LENGTH = 40;

export const identityQueries = {
	/** Empty until the person says it; null where there never was an identity
	 * tool. */
	name: () =>
		queryOptions({
			queryKey: keys.identityName,
			// The first screen waits for it to change with nothing showing it, for as
			// long as the person takes.
			gcTime: Infinity,
			queryFn: () => commands.identityName(),
		}),

	avatarUrl: () =>
		queryOptions({
			queryKey: keys.identityAvatarUrl,
			queryFn: async () => jpegUrl(await commands.identityAvatarJpeg()),
		}),
};

/** `chosenAvatarUrl`: null for no picture, missing to leave it as it was. */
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
		// Also while nothing shows it, as before the launcher's first time.
		refetchType: 'all',
	});
}

/** Also resolves if it can't be known: it is asked again the next time. */
export function untilIdentityIsFilledIn(): Promise<void> {
	const { queryKey } = identityQueries.name();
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
