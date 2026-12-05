import { watcher } from 'signalium';
import type { Readable } from 'svelte/store';

export function useSignal<T>(read: () => T): Readable<T> {
	const watched = watcher(read);
	return {
		subscribe: set => {
			const emit = () => set(watched.value as T);
			const stopListening = watched.addListener(emit);
			emit();
			return stopListening;
		},
	};
}
