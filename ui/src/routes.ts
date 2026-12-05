import Create from './pages/Create.svelte';
import Launcher from './pages/Launcher.svelte';
import Obrador from './pages/Obrador.svelte';
import ProfileSetup from './pages/ProfileSetup.svelte';
import Tool from './pages/Tool.svelte';

export default [
	{ path: '/', component: Launcher },
	{ path: '/profile/', component: ProfileSetup },
	{ path: '/create/', component: Create },
	{ path: '/obrador/:toolId/', component: Obrador },
	{ path: '/tool/:toolId/', component: Tool },
];
