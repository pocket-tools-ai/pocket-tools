<script lang="ts">
	import {
		mdiCheck,
		mdiContentCopy,
		mdiFileExportOutline,
		mdiLinkVariantRemove,
		mdiShareVariantOutline,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		BlockFooter,
		Button,
		List,
		ListItem,
		Navbar,
		Page,
		Preloader,
		f7,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import { alertFailure, toast } from '../lib/dialogs';
	import { messageOf } from '../lib/errors';
	import { m } from '../lib/paraglide/messages.js';
	import { inviteLinkQuery, resetInviteLink } from '../lib/invite-link';
	import { qrCode } from '../lib/qr-code';
	import { toolQueries } from '../lib/queries/tools';
	import { openShareSheet } from '../lib/share-sheet';
	import { exportTool } from '../lib/tool-actions';

	let { f7route }: { f7route: { params: { toolId: string } } } = $props();

	const toolId = $derived(f7route.params.toolId);
	const toolQuery = createQuery(() => toolQueries.tool(toolId));
	const linkQuery = createQuery(() => inviteLinkQuery(toolId));
	const tool = $derived(toolQuery.data);
	const link = $derived(linkQuery.data);

	const SHOWN_COPIED_MS = 1500;
	let isShownCopied = $state(false);

	async function copy(link: string) {
		try {
			await navigator.clipboard.writeText(link);
		} catch {
			// The text can still be selected and copied by hand.
			return;
		}
		isShownCopied = true;
		setTimeout(() => (isShownCopied = false), SHOWN_COPIED_MS);
		toast(m.copied());
	}

	function share(link: string) {
		openShareSheet(link).catch(error =>
			alertFailure(m.tool_share_failed(), error),
		);
	}
</script>

<Page name="invite" data-testid="invite-page">
	<Navbar
		title={tool ? m.tool_invite_title({ name: tool.name }) : m.tool_invite()}
		backLink
		transparent={!theme.ios}
	/>
	<div class="column">
		{#if link}
			<Block>
				<p class="warning" data-testid="invite-warning">
					{m.tool_invite_warning()}
				</p>
				<!-- Its own markup, with nothing of the link's in it but black squares. -->
				{@html qrCode(link)}
				<p class="copyable-text" data-testid="copyable-text">{link}</p>
			</Block>

			<!-- Handlers go in as onClick: an onclick would also land on the list
			     item, and run twice. -->
			<List insetIos strongIos dividersIos>
				<ListItem
					link="#"
					noChevron
					title={m.copy_link()}
					data-testid="invite-copy"
					onClick={() => copy(link)}
				>
					{#snippet media()}
						<MdiIcon path={isShownCopied ? mdiCheck : mdiContentCopy} />
					{/snippet}
				</ListItem>
				<!-- A computer has no share sheet. -->
				{#if !f7.device.desktop}
					<ListItem
						link="#"
						noChevron
						title={m.share_link()}
						data-testid="invite-share"
						onClick={() => share(link)}
					>
						{#snippet media()}
							<MdiIcon path={mdiShareVariantOutline} />
						{/snippet}
					</ListItem>
				{/if}
				{#if tool}{@render exportAsFile()}{/if}
			</List>

			{#if tool?.isAuthor}
				<List insetIos strongIos>
					<ListItem
						link="#"
						noChevron
						data-testid="invite-reset"
						onClick={() => resetInviteLink(tool)}
					>
						{#snippet media()}
							<span class="text-color-red">
								<MdiIcon path={mdiLinkVariantRemove} />
							</span>
						{/snippet}
						{#snippet title()}
							<span class="text-color-red">{m.tool_invite_reset()}</span>
						{/snippet}
					</ListItem>
				</List>
				<BlockFooter>{m.tool_invite_reset_hint()}</BlockFooter>
			{/if}
		{:else if linkQuery.isError}
			<Block class="text-align-center" data-testid="invite-failed">
				<p>{m.tool_invite_failed()}</p>
				<p class="why">{messageOf(linkQuery.error)}</p>
				<Button fill round onClick={() => linkQuery.refetch()}>
					{m.account_try_again()}
				</Button>
			</Block>
			{#if tool}<List insetIos strongIos>{@render exportAsFile()}</List>{/if}
		{:else if linkQuery.isPending}
			<Block class="text-align-center"><Preloader /></Block>
		{:else}
			<Block data-testid="invite-none"><p>{m.tool_invite_none()}</p></Block>
			{#if tool}<List insetIos strongIos>{@render exportAsFile()}</List>{/if}
		{/if}
	</div>
</Page>

{#snippet exportAsFile()}
	<ListItem
		link="#"
		noChevron
		title={m.tool_invite_export()}
		footer={m.tool_invite_export_hint()}
		data-testid="invite-export"
		onClick={() => tool && exportTool(tool)}
	>
		{#snippet media()}
			<MdiIcon path={mdiFileExportOutline} />
		{/snippet}
	</ListItem>
{/snippet}

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}

	.warning {
		margin: 0;
		text-align: center;
		text-wrap: pretty;
		line-height: 1.45;
	}

	.why {
		color: var(--f7-block-footer-text-color);
	}
</style>
