<script module lang="ts">
	import type { RenderOutcome, RenderReport } from './bindings';

	// Each time the tool editor's coding agent checks an attempt, its files
	// are shown here as on a phone, out of sight. A probe in the page
	// measures it and says what it found, which goes to the check.

	// Only here is it known that the page is still silent, and only here can
	// it be let go.
	const RENDER_TIMEOUT_SECONDS = 10;

	interface Rendering {
		id: number;
		editorId: string;
		frame?: HTMLIFrameElement;
		finishRendering: (page: RenderOutcome) => void;
	}

	const rendering = $state<Rendering[]>([]);
	let lastId = 0;
	let mounted = 0;

	/** Shows the files of the editor's attempt, and resolves with what the
	 * page showed, or at once once `stop` aborts. */
	export function renderAttempt(
		editorId: string,
		stop?: AbortSignal,
	): Promise<RenderOutcome> {
		if (mounted === 0) {
			return Promise.resolve({
				couldNotRender: 'this window has nowhere to show a tool',
			});
		}
		return new Promise(resolve => {
			const id = ++lastId;
			const giveUp = setTimeout(
				() => finishRendering({ didNotFinishWithin: RENDER_TIMEOUT_SECONDS }),
				RENDER_TIMEOUT_SECONDS * 1000,
			);
			const stopped = () => finishRendering({ couldNotRender: 'stopped' });
			function finishRendering(page: RenderOutcome) {
				clearTimeout(giveUp);
				stop?.removeEventListener('abort', stopped);
				const at = rendering.findIndex(render => render.id === id);
				if (at !== -1) rendering.splice(at, 1);
				resolve(page);
			}
			stop?.addEventListener('abort', stopped, { once: true });
			rendering.push({ id, editorId, finishRendering });
		});
	}

	function onMessage(
		event: MessageEvent<{ toolRender?: true; report: RenderReport }>,
	) {
		if (event.data?.toolRender !== true) return;
		const from = rendering.find(
			({ frame }) => frame?.contentWindow === event.source,
		);
		from?.finishRendering({ rendered: event.data.report });
	}
</script>

<script lang="ts">
	import ToolFrame from './ToolFrame.svelte';
	import { ToolApi } from './tool-api';
	import { toolFileUrl } from './tool-files';

	$effect(() => {
		mounted++;
		window.addEventListener('message', onMessage);
		return () => {
			mounted--;
			window.removeEventListener('message', onMessage);
		};
	});
</script>

{#each rendering as render (render.id)}
	<!-- Not inert: that could keep the probe's hit tests from finding anything. -->
	<div class="screen" aria-hidden="true">
		<ToolFrame
			api={new ToolApi({ renderOfEditor: render.editorId })}
			src={toolFileUrl(`${render.editorId}.render`, 'index.html')}
			bind:frame={render.frame}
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
