<script module lang="ts">
	import {
		type BridgedCallPermissions,
		type CallTargets,
		type PermissionsDecision,
		commands,
	} from './bindings';
	import { mutate } from './queries/client';
	import type { Person } from './tool-api';

	// One of the person's tools calls another: they say which may answer.

	interface PendingDecision {
		permissions: BridgedCallPermissions;
		/** Null where permissions are managed, with no call waiting. */
		callTargets: CallTargets | null;
		chosenBefore: string[];
		/** With whether they decided. */
		done: (decided: boolean) => void;
	}

	let pending = $state<PendingDecision | null>(null);
	let dismissConfirmation = () => {};

	function open(decision: PendingDecision) {
		pending?.done(false);
		pending = decision;
	}

	/** Asks the person at the screen of the tool that calls. */
	export const personOnScreen: Person = {
		decidePermissions: ({ permissions, callTargets, targetsToCall }) =>
			new Promise(done => {
				open({
					permissions,
					callTargets,
					chosenBefore: targetsToCall,
					done,
				});
			}),
		confirmChange: ({ title, targetName }) =>
			new Promise(resolve => {
				const dialog = f7.dialog.confirm(
					m.bridged_call_confirm({
						title: escapeHtml(title),
						target: escapeHtml(targetName),
					}),
					m.bridged_call_confirm_title(),
					() => resolve(true),
				);
				// Android's back button closes it with no answer.
				dialog.on('closed', () => resolve(false));
				dismissConfirmation = () => {
					dialog.close();
					resolve(false);
				};
			}),
	};

	/** For when the tool that asked is no longer on screen. */
	export function dismissQuestions() {
		pending?.done(false);
		pending = null;
		dismissConfirmation();
	}

	export function managePermissions(permissions: BridgedCallPermissions) {
		open({
			permissions,
			callTargets: null,
			chosenBefore: grantedOf(permissions),
			done: () => {},
		});
	}

	export function grantedOf({ targets }: BridgedCallPermissions): string[] {
		return targets
			.filter(({ permission }) => permission === 'granted')
			.map(({ toolId }) => toolId);
	}
</script>

<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Badge,
		BlockTitle,
		Button,
		List,
		ListItem,
		f7,
	} from 'framework7-svelte';

	import type { Dialog } from 'framework7/components/dialog';

	import { orTellWhy } from './dialogs';
	import { escapeHtml } from './html';
	import { m } from './paraglide/messages.js';
	import { getLocale } from './paraglide/runtime.js';
	import { toolQueries } from './queries/tools';

	const installed = createQuery(() => toolQueries.installed());
	const toolOf = (toolId: string) =>
		installed.data?.find(tool => tool.id === toolId);

	const permissions = $derived(pending?.permissions);
	const choosesOne = $derived(pending?.callTargets === 'one');
	const undecided = $derived(
		(permissions?.targets ?? [])
			.filter(({ permission }) => permission === null)
			.map(({ toolId }) => toolId),
	);
	const chosenBefore = $derived(pending?.chosenBefore ?? []);

	let chosen = $state<string[]>([]);
	let preferred = $state<string | null>(null);
	let element: HTMLElement;
	let dialog: Dialog.Dialog | undefined;
	let decision: PermissionsDecision | undefined;

	$effect(() => {
		if (!pending) {
			dialog?.close();
			return;
		}
		const all = undecided;
		const isFirstTime = chosenBefore.length === 0;
		const isClear = !choosesOne || all.length === 1;
		const isManaged = pending.callTargets === null;
		chosen = isFirstTime && isClear && !isManaged ? all : chosenBefore;
		preferred = pending.permissions.preferred;
		decision = undefined;
		dialog ??= createDialog();
		// As a system's: what a tool asks for is answered, not tapped away.
		dialog.params.closeByBackdropClick = isManaged;
		dialog.open();
	});

	function createDialog() {
		const created = f7.dialog.create({ el: element });
		created.on('closed', saveDecision);
		return created;
	}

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
							pending?.callTargets === null &&
							preferred !== null &&
							tools.includes(preferred)
								? preferred
								: null,
					};
		dialog?.close();
	}

	async function saveDecision() {
		const closing = pending;
		if (!closing) return;
		const decided = decision;
		pending = null;
		if (!decided) return closing.done(false);
		const { caller, functionHash, targets } = closing.permissions;
		const shown = targets.map(({ toolId }) => toolId);
		const saved = await orTellWhy(m.bridged_call_save_failed(), async () => {
			await mutate(
				commands.setBridgedCallPermissions(
					caller,
					functionHash,
					shown,
					decided,
				),
			);
			return true;
		});
		closing.done(saved ?? false);
	}

	const heading = $derived.by(() => {
		if (!permissions) return '';
		const caller = { caller: permissions.callerName };
		if (permissions.readOnly) return m.bridged_call_reads(caller);
		if (permissions.destructive) return m.bridged_call_changes(caller);
		return m.bridged_call_adds(caller);
	});
</script>

<div
	bind:this={element}
	class="dialog dialog-buttons-vertical bridged-call-dialog"
	role="alertdialog"
	aria-labelledby="bridged-call-title"
	data-testid="bridged-call-dialog"
>
	{#if permissions}
		<div class="dialog-inner">
			<div class="dialog-title" id="bridged-call-title">{heading}</div>
			<div class="dialog-text">«{permissions.title}»</div>
			<List dividersIos>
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
			{#if pending?.callTargets === null && chosen.length > 1}
				<BlockTitle>{m.bridged_call_preferred()}</BlockTitle>
				<List dividersIos>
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
			<p class="hint">
				{#if !permissions.readOnly}
					{m.bridged_call_writes_hint()}
					{#if chosen.length > 0}
						{m.bridged_call_writes_shares_hint({
							caller: permissions.callerName,
							target: chosenNames,
						})}
					{/if}
				{:else if chosen.length > 0}
					{m.bridged_call_reads_hint({
						caller: permissions.callerName,
						target: chosenNames,
					})}
				{/if}
				{#if permissions.destructive}{m.bridged_call_changes_hint()}{/if}
			</p>
		</div>
		<div class="dialog-buttons">
			<Button
				class="dialog-button"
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
					class="dialog-button"
					round
					large
					tonal
					onClick={() => decide(chosenBefore)}
					data-testid="bridged-call-leave"
				>
					{m.bridged_call_leave_as_it_was()}
				</Button>
			{:else}
				<Button
					class="dialog-button"
					round
					large
					tonal
					onClick={() => decide([])}
					data-testid="bridged-call-refuse"
				>
					{m.bridged_call_refuse()}
				</Button>
			{/if}
		</div>
	{/if}
</div>

<style>
	.bridged-call-dialog {
		--f7-dialog-width: min(340px, calc(100vw - 32px));
	}

	/* However many tools there are, the buttons stay on the screen. */
	.dialog-inner {
		max-height: calc(100vh - 260px);
		overflow-y: auto;
		padding-block-end: 12px;
	}

	.bridged-call-dialog :global(.list) {
		margin: 12px calc(-1 * var(--f7-list-item-padding-horizontal));
	}

	.bridged-call-dialog :global(.block-title) {
		margin: 16px 0 0;
	}

	.hint {
		margin: 0;
		font-size: 13px;
		opacity: 0.7;
	}

	.icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}
</style>
