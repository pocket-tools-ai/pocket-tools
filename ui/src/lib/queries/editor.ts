import { queryOptions } from '@tanstack/svelte-query';

import { commands } from '../bindings';
import { keys } from './keys';

export const editorQueries = {
	draft: (editorId: string) =>
		queryOptions({
			queryKey: keys.draft(editorId),
			queryFn: () => commands.draft(editorId),
		}),
};
