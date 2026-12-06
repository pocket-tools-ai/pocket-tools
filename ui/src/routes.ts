import Launcher from './pages/Launcher.svelte';
import Tool from './pages/Tool.svelte';

export default [
	{ path: '/', component: Launcher },
	{ path: '/tool/:toolId/', component: Tool },
];
