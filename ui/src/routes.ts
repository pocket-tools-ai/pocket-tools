import Authors from './pages/Authors.svelte';
import BridgedCall from './pages/BridgedCall.svelte';
import Feedback from './pages/Feedback.svelte';
import Help from './pages/Help.svelte';
import Home from './pages/Home.svelte';
import Identity from './pages/Identity.svelte';
import Invite from './pages/Invite.svelte';
import Permissions from './pages/Permissions.svelte';
import ProfileName from './pages/ProfileName.svelte';
import Tool from './pages/Tool.svelte';
import ToolEditor from './pages/ToolEditor.svelte';
import ToolPermissions from './pages/ToolPermissions.svelte';
import Usage from './pages/Usage.svelte';
import Welcome from './pages/Welcome.svelte';

export default [
	{ path: '/', component: Home },
	{ path: '/tool/:toolId/', component: Tool },
	{ path: '/tool/:toolId/permissions/', component: ToolPermissions },
	{ path: '/tool/:toolId/invite/', component: Invite },
	{ path: '/tool/:toolId/authors/', component: Authors },
	{ path: '/tool/:toolId/calls/:definitionHash/', component: BridgedCall },
	{ path: '/editor/:editorId/', component: ToolEditor },
	{ path: '/usage/', component: Usage },
	{ path: '/permissions/', component: Permissions },
	{ path: '/help/', component: Help },
	{ path: '/help/feedback/', component: Feedback },
	{ path: '/welcome/', component: Welcome },
	{ path: '/identity/', component: Identity },
	{ path: '/profile/name/', component: ProfileName },
];
