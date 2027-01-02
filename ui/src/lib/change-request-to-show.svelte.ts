import { f7 } from 'framework7-svelte';

type ChangeRequestToShow = { toolId: string; hash: string };

let toShow = $state<ChangeRequestToShow>();

/** Home shows it among the notifications, from wherever the person is. */
export function showChangeRequest(toolId: string, hash: string) {
	const { router } = f7.views.main;
	if (router.currentRoute.path !== '/') router.back('/', { force: true });
	f7.tab.show('#home-notifications');
	toShow = { toolId, hash };
}

export const changeRequestToShow = {
	get current() {
		return toShow;
	},
	/** Once shown, or once it is clear it is not there to show. */
	done() {
		toShow = undefined;
	},
};
