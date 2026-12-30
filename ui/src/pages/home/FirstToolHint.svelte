<script lang="ts">
	import LiftedHint from '../../lib/LiftedHint.svelte';
	import { m } from '../../lib/paraglide/messages.js';
	import type { Tool } from '../../lib/queries/tools';

	let { tool, onclose }: { tool: Tool; onclose(): void } = $props();
</script>

<LiftedHint about="tool-tile" corner={16} cardTestId="tool-hint" {onclose}>
	<!-- As the tool shows in the launcher, in the colours of the shade. -->
	{#snippet copy()}
		<div class="tool">
			{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
			<span>{tool.name}</span>
		</div>
	{/snippet}
	{#snippet card()}
		<p><b>{m.tool_hint_tap()}</b> {m.tool_hint_tap_opens()}</p>
		<p class="hold">
			<b>{m.tool_hint_hold()}</b>
			{m.tool_hint_hold_offers()}
		</p>
	{/snippet}
</LiftedHint>

<style>
	.tool {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 6px;
		color: #fff;
		font-size: 12px;
	}

	img {
		width: 64px;
		height: 64px;
		border-radius: 16px;
		box-shadow: 0 6px 24px rgb(0 0 0 / 35%);
	}

	span {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	p.hold {
		margin-top: 8px;
	}
</style>
