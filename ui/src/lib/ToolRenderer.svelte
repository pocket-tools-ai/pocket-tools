<script lang="ts">
	import {
		type PageShown,
		type RenderAsked,
		type RenderReport,
		commands,
		events,
	} from './bindings';
	import ToolFrame from './ToolFrame.svelte';
	import { ToolApi } from './tool-api';
	import { toolFileUrl } from './tool-files';

	// Each time the tool editor's coding agent checks a draft, the app asks
	// for it to be shown here as on a phone, out of sight. A probe in the
	// page measures it and says what it found, which goes back to the check.

	// Only here is it known that the page is still silent, and only here can
	// it be let go. The app gives up a few seconds later, for a page whose
	// busy loop keeps this timer from ever firing.
	const PATIENCE_SECONDS = 10;

	let rendering = $state<RenderAsked[]>([]);
	const frames = $state<Record<number, HTMLIFrameElement | undefined>>({});
	const giveUps = new Map<number, ReturnType<typeof setTimeout>>();

	function answer(request: number, page: PageShown) {
		clearTimeout(giveUps.get(request));
		giveUps.delete(request);
		delete frames[request];
		rendering = rendering.filter(asked => asked.request !== request);
		commands
			.draftRendered(request, page)
			.catch(error => console.error('Could not hand back a render', error));
	}

	function onMessage(
		event: MessageEvent<{ toolRender?: true; report: RenderReport }>,
	) {
		if (event.data?.toolRender !== true) return;
		const from = rendering.find(
			({ request }) => frames[request]?.contentWindow === event.source,
		);
		if (from) answer(from.request, { rendered: event.data.report });
	}

	$effect(() => {
		window.addEventListener('message', onMessage);
		const stopListening = events.renderDraft.listen(({ payload }) => {
			rendering.push(payload);
			giveUps.set(
				payload.request,
				setTimeout(
					() =>
						answer(payload.request, {
							didNotFinishWithin: PATIENCE_SECONDS,
						}),
					PATIENCE_SECONDS * 1000,
				),
			);
		});
		return () => {
			window.removeEventListener('message', onMessage);
			stopListening.then(stop => stop()).catch(() => {});
			giveUps.forEach(clearTimeout);
		};
	});
</script>

{#each rendering as { request, editorId } (request)}
	<!-- Not inert: that could keep the probe's hit tests from finding anything. -->
	<div class="screen" aria-hidden="true">
		<ToolFrame
			api={new ToolApi({ render: editorId })}
			src={toolFileUrl(`${editorId}.render`, 'index.html')}
			bind:frame={frames[request]}
		/>
	</div>
{/each}

<style>
	/* A phone's screen, out of sight: laid out as it would be, never seen. */
	.screen {
		position: fixed;
		left: -10000px;
		top: 0;
		width: 390px;
		height: 844px;
		pointer-events: none;
	}
</style>
