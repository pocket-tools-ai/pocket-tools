import { queryOptions } from '@tanstack/svelte-query';

import { commands } from '../bindings';
import { keys } from './keys';

export const gatewayQueries = {
	credits: () =>
		queryOptions({
			queryKey: keys.credits,
			queryFn: () => commands.credits(),
			// The voice spends them too, with no command to tell of it.
			staleTime: 0,
		}),
};
