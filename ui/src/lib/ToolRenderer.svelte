<script lang="ts">
	import { listen } from '@tauri-apps/api/event';

	import { backend, type PageShown, type RenderReport } from './backend';
	import ToolFrame from './ToolFrame.svelte';

	// Each time the tool editor's coding agent checks a draft, the app asks
	// for it to be shown here as on a phone, out of sight. A probe in the
	// page measures it and says what it found, which goes back to the check.

	interface RenderAsked {
		request: number;
		editorId: string;
	}

	// The app stops waiting at ten seconds: a page still silent by then is
	// let go.
	const PATIENCE_MS = 10_000;

	let rendering = $state<RenderAsked[]>([]);
	const frames = $state<Record<number, HTMLIFrameElement | undefined>>({});
	const giveUps = new Map<number, ReturnType<typeof setTimeout>>();

	function answer(request: number, page: PageShown) {
		clearTimeout(giveUps.get(request));
		giveUps.delete(request);
		delete frames[request];
		rendering = rendering.filter(asked => asked.request !== request);
		backend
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
		const stopListening = listen<RenderAsked>('render-draft', ({ payload }) => {
			rendering.push(payload);
			giveUps.set(
				payload.request,
				setTimeout(
					() =>
						answer(payload.request, {
							notRendered: 'the page never said what it showed',
						}),
					PATIENCE_MS,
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
			api={backend.renderApi(editorId)}
			src={backend.renderUrl(editorId, 'index.html')}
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
