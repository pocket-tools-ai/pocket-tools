<script lang="ts">
	import { mdiViewGridOutline } from '@mdi/js';
	import { Page } from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { invoke } from '@tauri-apps/api/core';

	import { m } from '../lib/paraglide/messages.js';

	let {
		f7router,
		f7route,
	}: {
		f7router: { back: () => void };
		f7route: { params: { toolId: string } };
	} = $props();

	const toolId = $derived(f7route.params.toolId);

	// The tool's network runs only while the tool is on screen.
	let networkOpen = $state(false);
	$effect(() => {
		const opened = toolId;
		invoke('open_tool', { toolId: opened })
			.then(() => (networkOpen = true))
			.catch(error => console.error(`Could not open ${opened}`, error));
		return () => {
			networkOpen = false;
			invoke('close_tool', { toolId: opened });
		};
	});
</script>

<Page name="tool" data-testid="tool-page" noNavbar noToolbar>
	<div class="full-screen">
		{#if networkOpen}
			<ToolFrame {toolId} />
		{/if}
	</div>
	<!-- The tool fills the screen and swallows every touch, so this is the
	     one way back that works on every platform. -->
	<button
		type="button"
		class="leave"
		aria-label={m.tool_leave()}
		onclick={() => f7router.back()}
		data-testid="tool-leave"
	>
		<MdiIcon path={mdiViewGridOutline} size={18} />
	</button>
</Page>

<style>
	.full-screen {
		height: 100%;
	}

	.leave {
		position: absolute;
		inset-block-end: calc(10px + env(safe-area-inset-bottom));
		inset-inline-start: 50%;
		translate: -50% 0;
		width: 56px;
		height: 28px;
		border: 0;
		border-radius: 14px;
		background: rgb(0 0 0 / 45%);
		color: #fff;
		display: grid;
		place-items: center;
		z-index: 10;
	}
</style>
