import Account from './pages/Account.svelte';
import BridgedCall from './pages/BridgedCall.svelte';
import Identity from './pages/Identity.svelte';
import IdentityPermissions from './pages/IdentityPermissions.svelte';
import Launcher from './pages/Launcher.svelte';
import Tool from './pages/Tool.svelte';
import ToolEditor from './pages/ToolEditor.svelte';
import ToolManagement from './pages/ToolManagement.svelte';

export default [
	{ path: '/', component: Launcher },
	{ path: '/tool/:toolId/', component: Tool },
	{ path: '/tool/:toolId/manage/', component: ToolManagement },
	{ path: '/tool/:toolId/calls/:functionHash/', component: BridgedCall },
	{ path: '/editor/:editorId/', component: ToolEditor },
	{ path: '/account/', component: Account },
	{ path: '/identity/', component: Identity },
	{ path: '/identity/permissions/', component: IdentityPermissions },
];
