import Account from './pages/Account.svelte';
import Launcher from './pages/Launcher.svelte';
import Tool from './pages/Tool.svelte';
import ToolEditor from './pages/ToolEditor.svelte';
import ToolManagement from './pages/ToolManagement.svelte';

export default [
	{ path: '/', component: Launcher },
	{ path: '/tool/:toolId/', component: Tool },
	{ path: '/tool/:toolId/manage/', component: ToolManagement },
	{ path: '/editor/:editorId/', component: ToolEditor },
	{ path: '/account/', component: Account },
];
