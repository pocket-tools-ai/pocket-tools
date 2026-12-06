import Launcher from './pages/Launcher.svelte';
import ProfileSetup from './pages/ProfileSetup.svelte';
import Tool from './pages/Tool.svelte';

export default [
	{ path: '/', component: Launcher },
	{ path: '/profile/', component: ProfileSetup },
	{ path: '/tool/:toolId/', component: Tool },
];
