<script module lang="ts">
	import {
		type BridgedCallPermissions,
		type PausedFor,
		type PermissionsDecision,
		type ResumedWith,
		type WhoAnswers,
		commands,
	} from './bindings';
	import { mutate } from './queries/client';

	// One of the person's tools calls another: they say which may answer.
	// One dialog at a time, however many wait.

	interface PendingDecision {
		permissions: BridgedCallPermissions;
		/** Null where permissions are managed, with no call waiting. */
		whoAnswers: WhoAnswers | null;
		chosenBefore: string[];
		/** With whether they decided. */
		done: (decided: boolean) => void;
	}

	let pending = $state<PendingDecision[]>([]);
	/** Closed without deciding: not asked again until the tool is opened
	 * again. */
	const leftForLater = new Set<string>();

	export function managePermissions(permissions: BridgedCallPermissions) {
		pending.push({
			permissions,
			whoAnswers: null,
			chosenBefore: grantedOf(permissions),
			done: () => {},
		});
	}

	export function grantedOf({ targets }: BridgedCallPermissions): string[] {
		return targets
			.filter(({ permission }) => permission === 'granted')
			.map(({ toolId }) => toolId);
	}

	/** For when the tool is no longer on screen. */
	export function dropPendingDecisions() {
		for (const { done } of pending) done(false);
		pending = [];
		leftForLater.clear();
	}

	/** Resolves with whether the person decided. */
	async function decidePermissions(
		permissions: BridgedCallPermissions,
		whoAnswers: WhoAnswers,
		chosenBefore: string[],
	): Promise<boolean> {
		const { caller, functionHash } = permissions;
		const question = JSON.stringify([caller, functionHash, whoAnswers]);
		if (leftForLater.has(question)) return false;
		const decided = await new Promise<boolean>(done =>
			pending.push({ permissions, whoAnswers, chosenBefore, done }),
		);
		if (!decided) leftForLater.add(question);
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

	const current = $derived(pending[0]);
	const permissions = $derived(current?.permissions);
	const choosesOne = $derived(current?.whoAnswers === 'thePreferred');
	const undecided = $derived(
		(permissions?.targets ?? [])
			.filter(({ permission }) => permission === null)
			.map(({ toolId }) => toolId),
	);
	const chosenBefore = $derived(current?.chosenBefore ?? []);

	let chosen = $state<string[]>([]);
	let preferred = $state<string | null>(null);
	let opened = $state(false);
	let decision: PermissionsDecision | undefined;

	$effect(() => {
		if (!current) {
			opened = false;
			return;
		}
		const all = undecided;
		const isFirstTime = chosenBefore.length === 0;
		const isClear = !choosesOne || all.length === 1;
		const isManaged = current.whoAnswers === null;
		chosen = isFirstTime && isClear && !isManaged ? all : chosenBefore;
		preferred = current.permissions.preferred;
		decision = undefined;
		opened = true;
	});

	const nameOf = (toolId: string) => toolOf(toolId)?.name ?? '';
	const chosenNames = $derived(
		new Intl.ListFormat(getLocale()).format(chosen.map(nameOf)),
	);

	function toggle(toolId: string) {
		if (chosen.includes(toolId)) chosen = chosen.filter(id => id !== toolId);
		else chosen = choosesOne ? [toolId] : [...chosen, toolId];
	}

	function decide(tools: string[]) {
		const [target] = tools;
		decision =
			choosesOne && target
				? { kind: 'prefer', target }
				: {
						kind: 'grant',
						targets: [...tools],
						preferred:
							current.whoAnswers === null &&
							preferred !== null &&
							tools.includes(preferred)
								? preferred
								: null,
					};
		opened = false;
	}

	async function saveDecision() {
		opened = false;
		const [closing] = pending;
		if (!closing) return;
		const decided = decision;
		pending = pending.slice(1);
		if (!decided) return closing.done(false);
		const { caller, functionHash, targets } = closing.permissions;
		const shown = targets.map(({ toolId }) => toolId);
		const saving = mutate(
			commands.setBridgedCallPermissions(caller, functionHash, shown, decided),
		);
		closing.done(await saving.then(() => true).catch(() => false));
	}

	function confirmChange(title: string, target: string): Promise<boolean> {
		return new Promise(agreed => {
			f7.dialog.confirm(
				m.bridged_call_confirm({
					title: escapeHtml(title),
					target: escapeHtml(nameOf(target)),
				}),
				m.bridged_call_confirm_title(),
				() => agreed(true),
				() => agreed(false),
			);
		});
	}

	async function openDialogFor(pausedFor: PausedFor): Promise<ResumedWith> {
		if (pausedFor.kind === 'confirmChange') {
			const { title, target } = pausedFor;
			return (await confirmChange(title, target))
				? 'changeConfirmed'
				: 'changeRefused';
		}
		const { permissions, whoAnswers, targetsThatAnswer } = pausedFor;
		return (await decidePermissions(permissions, whoAnswers, targetsThatAnswer))
			? 'permissionsDecided'
			: 'nothingDecided';
	}

	$effect(() => {
		const listening = events
			.bridgedCallPaused(getCurrentWebviewWindow())
			.listen(async ({ payload: { pauseId, pausedFor } }) => {
				const resumedWith = await openDialogFor(pausedFor);
				await commands.resumeBridgedCall(pauseId, resumedWith);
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
	onSheetClosed={saveDecision}
	data-testid="bridged-call-sheet"
>
	{#if permissions}
		<BlockTitle medium>{permissions.title}</BlockTitle>
		<Block>{heading}</Block>
		<List insetIos strongIos dividersIos>
			{#each permissions.targets as target (target.toolId)}
				{@const tool = toolOf(target.toolId)}
				<ListItem
					checkbox={!choosesOne}
					radio={choosesOne}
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
		{#if current.whoAnswers === null && chosen.length > 1}
			<BlockTitle>{m.bridged_call_preferred()}</BlockTitle>
			<List insetIos strongIos dividersIos>
				{#each chosen as toolId (toolId)}
					<ListItem
						radio
						name="preferred"
						title={nameOf(toolId)}
						checked={preferred === toolId}
						onChange={() => (preferred = toolId)}
						data-testid="bridged-call-preferred"
					/>
				{/each}
			</List>
		{/if}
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
