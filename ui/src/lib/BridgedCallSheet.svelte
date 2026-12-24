<script module lang="ts">
	import { type PersonQuestion, type TargetChoice, commands } from './bindings';
	import { mutate } from './queries/client';

	// One of the person's tools calls another: they say which may answer.
	// One dialog at a time, however many wait.

	interface Waiting {
		choice: TargetChoice;
		/** With whether they decided. */
		done: (decided: boolean) => void;
	}

	let waiting = $state<Waiting[]>([]);
	/** Closed without deciding: not asked again until the tool is opened
	 * again. */
	const leftForLater = new Set<string>();

	/** Has the person choose, and resolves with whether they did. */
	export function chooseTargets(choice: TargetChoice): Promise<boolean> {
		return new Promise(done => waiting.push({ choice, done }));
	}

	/** For when the tool is no longer on screen. */
	export function leaveQuestions() {
		for (const { done } of waiting) done(false);
		waiting = [];
		leftForLater.clear();
	}

	async function chooseForCall(choice: TargetChoice): Promise<boolean> {
		const { caller, definition, onlyOne } = choice;
		const call = JSON.stringify([caller, definition, onlyOne]);
		if (leftForLater.has(call)) return false;
		const decided = await chooseTargets(choice);
		if (!decided) leftForLater.add(call);
		return decided;
	}
</script>

<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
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

	import { events } from './bindings';
	import { escapeHtml } from './html';
	import { m } from './paraglide/messages.js';
	import { getLocale } from './paraglide/runtime.js';
	import { toolQueries } from './queries/tools';

	const installed = createQuery(() => toolQueries.installed());
	const toolOf = (toolId: string) =>
		installed.data?.find(tool => tool.id === toolId);

	const current = $derived(waiting[0]);
	const choice = $derived(current?.choice);
	const undecided = $derived(targetsWith(choice, null));
	const chosenBefore = $derived(chosenIn(choice));

	let chosen = $state<string[]>([]);
	let opened = $state(false);
	let decision: string[] | undefined;

	function targetsWith(
		of: TargetChoice | undefined,
		wanted: 'granted' | null,
	): string[] {
		const targets = of?.targets ?? [];
		return targets
			.filter(({ permission }) => permission === wanted)
			.map(({ toolId }) => toolId);
	}

	function chosenIn(of: TargetChoice | undefined): string[] {
		const granted = targetsWith(of, 'granted');
		if (!of?.onlyOne) return granted;
		if (of.preferred) return granted.filter(id => id === of.preferred);
		return granted.length === 1 ? granted : [];
	}

	$effect(() => {
		if (!current) {
			opened = false;
			return;
		}
		const all = undecided;
		const isFirstTime = chosenBefore.length === 0;
		const isClear = !current.choice.onlyOne || all.length === 1;
		chosen = isFirstTime && isClear ? all : chosenBefore;
		decision = undefined;
		opened = true;
	});

	const chosenNames = $derived(
		new Intl.ListFormat(getLocale()).format(
			chosen.map(toolId => toolOf(toolId)?.name ?? ''),
		),
	);

	function toggle(toolId: string) {
		if (chosen.includes(toolId)) chosen = chosen.filter(id => id !== toolId);
		else chosen = choice.onlyOne ? [toolId] : [...chosen, toolId];
	}

	function decide(tools: string[]) {
		decision = [...tools];
		opened = false;
	}

	async function closed() {
		opened = false;
		const [closing] = waiting;
		if (!closing) return;
		const decided = decision;
		waiting = waiting.slice(1);
		if (!decided) return closing.done(false);
		const { caller, definition, onlyOne, targets } = closing.choice;
		const notChosen = targets
			.map(({ toolId }) => toolId)
			.filter(toolId => !decided.includes(toolId));
		const saving = mutate(
			commands.setBridgedCallTargets(
				caller,
				definition,
				onlyOne,
				decided,
				notChosen,
			),
		);
		closing.done(await saving.then(() => true).catch(() => false));
	}

	function confirmChange(title: string, target: string): Promise<boolean> {
		return new Promise(agreed => {
			f7.dialog.confirm(
				m.connection_confirm({
					title: escapeHtml(title),
					target: escapeHtml(toolOf(target)?.name ?? ''),
				}),
				m.connection_confirm_title(),
				() => agreed(true),
				() => agreed(false),
			);
		});
	}

	function ask(question: PersonQuestion): Promise<boolean> {
		return question.kind === 'chooseTargets'
			? chooseForCall(question.choice)
			: confirmChange(question.title, question.target);
	}

	$effect(() => {
		const listening = events
			.personAsked(getCurrentWebviewWindow())
			.listen(async ({ payload: { asked, question } }) => {
				await commands.answerPersonQuestion(asked, await ask(question));
			});
		return () => {
			listening.then(stop => stop()).catch(() => {});
		};
	});

	const heading = $derived.by(() => {
		if (!choice) return '';
		const caller = { caller: choice.callerName };
		return {
			reads: m.connection_reads(caller),
			adds: m.connection_adds(caller),
			changes: m.connection_changes(caller),
		}[choice.effect];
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
			{#each choice.targets as target (target.toolId)}
				{@const tool = toolOf(target.toolId)}
				<ListItem
					checkbox={!choice.onlyOne}
					radio={choice.onlyOne}
					name="target"
					title={tool?.name}
					checked={chosen.includes(target.toolId)}
					onChange={() => toggle(target.toolId)}
					data-testid="connection-target"
				>
					{#snippet media()}
						{#if tool?.iconUrl}<img
								class="icon"
								src={tool.iconUrl}
								alt=""
							/>{/if}
					{/snippet}
					{#snippet after()}
						{#if target.permission === null && chosenBefore.length > 0}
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
					caller: choice.callerName,
					target: chosenNames,
				})}
			{/if}
			{#if choice.effect === 'changes'}{m.connection_changes_hint()}{/if}
		</BlockFooter>
		<Block>
			<Button
				round
				large
				fill
				disabled={chosen.length === 0}
				onClick={() => decide(chosen)}
				data-testid="connection-allow"
			>
				{undecided.length > 0 ? m.connection_allow() : m.connection_save()}
			</Button>
			{#if undecided.length > 0 && chosenBefore.length > 0}
				<Button
					round
					large
					onClick={() => decide(chosenBefore)}
					data-testid="connection-leave"
				>
					{m.connection_leave_as_it_was()}
				</Button>
			{:else}
				<Button
					round
					large
					onClick={() => decide([])}
					data-testid="connection-refuse"
				>
					{m.connection_refuse()}
				</Button>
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
