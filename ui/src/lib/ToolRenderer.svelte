<script lang="ts">
	import { backend } from './backend';
	import {
		type PageShown,
		type RenderAsked,
		type RenderReport,
		events,
	} from './bindings';
	import ToolFrame from './ToolFrame.svelte';

	// Each time the tool editor's coding agent checks a draft, the app asks
	// for it to be shown here as on a phone, out of sight. A probe in the
	// page measures it and says what it found, which goes back to the check.

	// How long a page may take to load, settle and be measured. The app
	// waits for this answer however long it takes: only here is it known
	// that the page is still silent, and only here can it be let go.
	const PATIENCE_SECONDS = 10;

	let rendering = $state<RenderAsked[]>([]);
	const frames = $state<Record<number, HTMLIFrameElement | undefined>>({});
	const giveUps = new Map<number, ReturnType<typeof setTimeout>>();

	function answer(request: number, page: PageShown) {
		clearTimeout(giveUps.get(request));
		giveUps.delete(request);
		delete frames[request];
		rendering = rendering.filter(asked => asked.request !== request);
		backend.editor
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
							notRendered: `the page did not finish within ${PATIENCE_SECONDS} seconds`,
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
			api={backend.editor.renderApi(editorId)}
			src={backend.editor.renderUrl(editorId, 'index.html')}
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
