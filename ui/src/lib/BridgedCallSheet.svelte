<script module lang="ts">
	import {
		type PausedFor,
		type BridgedCallPermissions,
		commands,
	} from './bindings';
	import { mutate } from './queries/client';

	// One of the person's tools calls another: they say which may answer.
	// One dialog at a time, however many wait.

	interface Waiting {
		permissions: BridgedCallPermissions;
		/** With whether they decided. */
		done: (decided: boolean) => void;
	}

	let waiting = $state<Waiting[]>([]);
	/** Closed without deciding: not asked again until the tool is opened
	 * again. */
	const leftForLater = new Set<string>();

	/** Has the person choose, and resolves with whether they did. */
	export function decidePermissions(
		permissions: BridgedCallPermissions,
	): Promise<boolean> {
		return new Promise(done => waiting.push({ permissions, done }));
	}

	/** For when the tool is no longer on screen. */
	export function cancelPausedCalls() {
		for (const { done } of waiting) done(false);
		waiting = [];
		leftForLater.clear();
	}

	async function decideForCall(
		permissions: BridgedCallPermissions,
	): Promise<boolean> {
		const { caller, definition, onlyOne } = permissions;
		const call = JSON.stringify([caller, definition, onlyOne]);
		if (leftForLater.has(call)) return false;
		const decided = await decidePermissions(permissions);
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
	const permissions = $derived(current?.permissions);
	const undecided = $derived(
		(permissions?.targets ?? [])
			.filter(({ permission }) => permission === null)
			.map(({ toolId }) => toolId),
	);
	const chosenBefore = $derived(permissions?.answering ?? []);

	let chosen = $state<string[]>([]);
	let opened = $state(false);
	let decision: string[] | undefined;

	$effect(() => {
		if (!current) {
			opened = false;
			return;
		}
		const all = undecided;
		const isFirstTime = chosenBefore.length === 0;
		const isClear = !current.permissions.onlyOne || all.length === 1;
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
		else chosen = permissions.onlyOne ? [toolId] : [...chosen, toolId];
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
		const { caller, definition, onlyOne, targets } = closing.permissions;
		const notChosen = targets
			.map(({ toolId }) => toolId)
			.filter(toolId => !decided.includes(toolId));
		const saving = mutate(
			commands.setBridgedCallPermissions(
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
				m.bridged_call_confirm({
					title: escapeHtml(title),
					target: escapeHtml(toolOf(target)?.name ?? ''),
				}),
				m.bridged_call_confirm_title(),
				() => agreed(true),
				() => agreed(false),
			);
		});
	}

	function decided(pausedFor: PausedFor): Promise<boolean> {
		return pausedFor.kind === 'decidePermissions'
			? decideForCall(pausedFor.permissions)
			: confirmChange(pausedFor.title, pausedFor.target);
	}

	$effect(() => {
		const listening = events
			.bridgedCallPaused(getCurrentWebviewWindow())
			.listen(async ({ payload: { callId, pausedFor } }) => {
				if (await decided(pausedFor)) await commands.resumeBridgedCall(callId);
				else await commands.cancelBridgedCall(callId);
			});
		return () => {
			listening.then(stop => stop()).catch(() => {});
		};
	});

	const heading = $derived.by(() => {
		if (!permissions) return '';
		const caller = { caller: permissions.callerName };
		if (permissions.readOnly) return m.bridged_call_reads(caller);
		if (permissions.destructive) return m.bridged_call_changes(caller);
		return m.bridged_call_adds(caller);
	});
</script>

<Sheet
	{opened}
	backdrop
	swipeToClose
	style="height: auto"
	onSheetClosed={closed}
	data-testid="bridged-call-sheet"
>
	{#if permissions}
		<BlockTitle medium>{permissions.title}</BlockTitle>
		<Block>{heading}</Block>
		<List insetIos strongIos dividersIos>
			{#each permissions.targets as target (target.toolId)}
				{@const tool = toolOf(target.toolId)}
				<ListItem
					checkbox={!permissions.onlyOne}
					radio={permissions.onlyOne}
					name="target"
					title={tool?.name}
					checked={chosen.includes(target.toolId)}
					onChange={() => toggle(target.toolId)}
					data-testid="bridged-call-target"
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
							<Badge>{m.bridged_call_new()}</Badge>
						{/if}
					{/snippet}
				</ListItem>
			{/each}
		</List>
		<BlockFooter>
			{#if !permissions.readOnly}
				{m.bridged_call_writes_hint()}
			{:else if chosen.length > 0}
				{m.bridged_call_reads_hint({
					caller: permissions.callerName,
					target: chosenNames,
				})}
			{/if}
			{#if permissions.destructive}{m.bridged_call_changes_hint()}{/if}
		</BlockFooter>
		<Block>
			<Button
				round
				large
				fill
				disabled={chosen.length === 0}
				onClick={() => decide(chosen)}
				data-testid="bridged-call-allow"
			>
				{undecided.length > 0 ? m.bridged_call_allow() : m.bridged_call_save()}
			</Button>
			{#if undecided.length > 0 && chosenBefore.length > 0}
				<Button
					round
					large
					onClick={() => decide(chosenBefore)}
					data-testid="bridged-call-leave"
				>
					{m.bridged_call_leave_as_it_was()}
				</Button>
			{:else}
				<Button
					round
					large
					onClick={() => decide([])}
					data-testid="bridged-call-refuse"
				>
					{m.bridged_call_refuse()}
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
