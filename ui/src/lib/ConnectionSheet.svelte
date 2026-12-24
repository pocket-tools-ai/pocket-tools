<script module lang="ts">
	import type { Answerers, Choice } from './bindings';

	// One tool asks and others can answer: the person says which may. One
	// dialog at a time, however many questions wait.

	interface Asked {
		choice: Choice;
		decided: (answerers?: Answerers) => void;
	}

	interface ToConfirm {
		title: string;
		answering: string;
		agreed: (yes: boolean) => void;
	}

	const asked = $state<Asked[]>([]);
	const toConfirm = $state<ToConfirm[]>([]);

	/** Resolves with what the person decides, or nothing if they leave it
	 * for later. */
	export function chooseAnswerers(
		choice: Choice,
	): Promise<Answerers | undefined> {
		return new Promise(decided => asked.push({ choice, decided }));
	}

	/** Resolves with whether the person agrees to it now. */
	export function confirmChange(
		title: string,
		answering: string,
	): Promise<boolean> {
		return new Promise(agreed => toConfirm.push({ title, answering, agreed }));
	}
</script>

<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Badge,
		Block,
		BlockFooter,
		BlockTitle,
		Button,
		List,
		ListItem,
		Sheet,
		f7,
	} from 'framework7-svelte';

	import { escapeHtml } from './html';
	import { m } from './paraglide/messages.js';
	import { getLocale } from './paraglide/runtime.js';
	import { toolQueries } from './queries/tools';

	const installed = createQuery(() => toolQueries.installed());
	const toolOf = (toolId: string) =>
		installed.data?.find(tool => tool.id === toolId);

	const current = $derived(asked[0]);
	const choice = $derived(current?.choice);
	const wereChosen = $derived(
		choice?.candidates.filter(({ decision }) => decision === 'chosen') ?? [],
	);
	const undecided = $derived(
		choice?.candidates.filter(({ decision }) => decision === 'undecided') ?? [],
	);
	const manyMayAnswer = $derived(choice?.question.howMany === 'all');

	let chosen = $state<string[]>([]);
	let opened = $state(false);
	let answerers: Answerers | undefined;

	function chosenAtFirst(): string[] {
		if (wereChosen.length > 0) return wereChosen.map(({ toolId }) => toolId);
		if (manyMayAnswer || undecided.length === 1)
			return undecided.map(({ toolId }) => toolId);
		return [];
	}

	$effect(() => {
		if (!current) return;
		chosen = chosenAtFirst();
		answerers = undefined;
		opened = true;
	});

	const chosenNames = $derived(
		new Intl.ListFormat(getLocale()).format(
			chosen.map(toolId => toolOf(toolId)?.name ?? ''),
		),
	);

	function toggle(toolId: string) {
		if (chosen.includes(toolId)) chosen = chosen.filter(id => id !== toolId);
		else chosen = manyMayAnswer ? [...chosen, toolId] : [toolId];
	}

	function decide(chosenTools: string[]) {
		answerers = {
			chosen: chosenTools,
			turnedDown: choice.candidates
				.map(({ toolId }) => toolId)
				.filter(toolId => !chosenTools.includes(toolId)),
		};
		opened = false;
	}

	function closed() {
		opened = false;
		asked.shift()?.decided(answerers);
	}

	const heading = $derived.by(() => {
		if (!choice) return '';
		const asking = { asking: choice.askingName };
		return {
			reads: m.connection_reads(asking),
			adds: m.connection_adds(asking),
			changes: m.connection_changes(asking),
		}[choice.effect];
	});

	$effect(() => {
		const confirming = toConfirm[0];
		if (!confirming) return;
		const done = (yes: boolean) => () => {
			toConfirm.shift();
			confirming.agreed(yes);
		};
		f7.dialog.confirm(
			m.connection_confirm({
				title: escapeHtml(confirming.title),
				answering: escapeHtml(toolOf(confirming.answering)?.name ?? ''),
			}),
			m.connection_confirm_title(),
			done(true),
			done(false),
		);
	});
</script>

<Sheet
	{opened}
	backdrop
	swipeToClose
	style="height: auto"
	onSheetClosed={closed}
	data-testid="connection-sheet"
>
	{#if choice}
		<BlockTitle medium>{choice.title}</BlockTitle>
		<Block>{heading}</Block>
		<List insetIos strongIos dividersIos>
			{#each choice.candidates as candidate (candidate.toolId)}
				{@const tool = toolOf(candidate.toolId)}
				<ListItem
					checkbox={manyMayAnswer}
					radio={!manyMayAnswer}
					name="answerer"
					title={tool?.name}
					checked={chosen.includes(candidate.toolId)}
					onChange={() => toggle(candidate.toolId)}
					data-testid="connection-candidate"
				>
					{#snippet media()}
						{#if tool?.iconUrl}<img
								class="icon"
								src={tool.iconUrl}
								alt=""
							/>{/if}
					{/snippet}
					{#snippet after()}
						{#if candidate.decision === 'undecided' && wereChosen.length > 0}
							<Badge>{m.connection_new()}</Badge>
						{/if}
					{/snippet}
				</ListItem>
			{/each}
		</List>
		<BlockFooter>
			{#if choice.effect !== 'reads'}
				{m.connection_writes_hint()}
			{:else if chosen.length > 0}
				{m.connection_reads_hint({
					asking: choice.askingName,
					answering: chosenNames,
				})}
			{/if}
			{#if choice.effect === 'changes'}{m.connection_changes_hint()}{/if}
		</BlockFooter>
		<Block>
			{#if undecided.length > 0}
				<Button
					round
					large
					fill
					disabled={chosen.length === 0}
					onClick={() => decide([...chosen])}
					data-testid="connection-allow"
				>
					{m.connection_allow()}
				</Button>
				<Button
					round
					large
					onClick={() => decide(wereChosen.map(({ toolId }) => toolId))}
					data-testid="connection-refuse"
				>
					{wereChosen.length > 0
						? m.connection_leave_as_it_was()
						: m.connection_refuse()}
				</Button>
			{:else}
				<Button
					round
					large
					fill
					onClick={() => decide([...chosen])}
					data-testid="connection-allow"
				>
					{m.connection_save()}
				</Button>
				{#if wereChosen.length > 0}
					<!-- The only way out of a radio button once it is on. -->
					<Button
						round
						large
						onClick={() => decide([])}
						data-testid="connection-refuse"
					>
						{m.connection_refuse()}
					</Button>
				{/if}
			{/if}
		</Block>
	{/if}
</Sheet>

<style>
	.icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}
</style>
