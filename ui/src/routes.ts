import ChangeRequests from './pages/ChangeRequests.svelte';
import Launcher from './pages/Launcher.svelte';
import Tool from './pages/Tool.svelte';
import ToolEditor from './pages/ToolEditor.svelte';

export default [
	{ path: '/', component: Launcher },
	{ path: '/tool/:toolId/', component: Tool },
	{ path: '/change-requests/:toolId/', component: ChangeRequests },
	{ path: '/editor/:editorId/', component: ToolEditor },
];
