<script lang="ts">
	import {
		mdiCogOutline,
		mdiHomeOutline,
		mdiPlus,
		mdiBellOutline,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Link,
		NavRight,
		Navbar,
		Page,
		Tab,
		Tabs,
		Toolbar,
		f7,
		theme,
	} from 'framework7-svelte';

	import LiftedHint from '../lib/LiftedHint.svelte';
	import MdiIcon from '../lib/MdiIcon.svelte';
	import { commands } from '../lib/bindings';
	import { alertOnFailure } from '../lib/dialogs';
	import {
		closeExplanation,
		explainOnce,
		isExplanationOnScreen,
	} from '../lib/first-steps.svelte';
	import { areOpenRequestsUnderWay } from '../lib/open-requests-under-way.svelte';
	import { m } from '../lib/paraglide/messages.js';
	import { openPastedToolLink } from '../lib/paste-tool-link';
	import { showEditor } from '../lib/show-editor';
	import { countUnseenAnswers } from '../lib/change-request-answers';
	import {
		authorRequests,
		myRequests,
		requestsToAnswer,
	} from '../lib/requests-of-all-tools.svelte';
	import { toolQueries } from '../lib/queries/tools';
	import FirstToolHint from './home/FirstToolHint.svelte';
	import NotificationsTab from './home/NotificationsTab.svelte';
	import SettingsTab from './home/SettingsTab.svelte';
	import ToolsTab from './home/ToolsTab.svelte';

	const TABS = [
		{
			id: 'tools',
			icon: mdiHomeOutline,
			label: m.home_tab_home,
			title: m.launcher_title,
		},
		{
			id: 'notifications',
			icon: mdiBellOutline,
			label: m.home_tab_notifications,
			title: m.home_tab_notifications,
		},
		{
			id: 'settings',
			icon: mdiCogOutline,
			label: m.home_tab_settings,
			title: m.home_tab_settings,
		},
	] as const;
	type TabId = (typeof TABS)[number]['id'];

	let shown = $state<TabId>('tools');
	const toAnswer = requestsToAnswer();
	const wantToBeAuthors = authorRequests();
	const sent = myRequests();
	const notificationsBadge = $derived(
		toAnswer.all.length +
			wantToBeAuthors.all.length +
			countUnseenAnswers(sent.all),
	);
	const tools = createQuery(() => toolQueries.inLauncher());
	// Under another page, or before what the person came for has been offered,
	// nobody would see it.
	let isOnScreen = $state(true);
	const stepToExplain = $derived.by(() => {
		if (!isOnScreen || shown !== 'tools' || areOpenRequestsUnderWay())
			return undefined;
		if (tools.data?.length === 0) return 'makeATool';
		if (tools.data?.length === 1) return 'openAToolsMenu';
		return undefined;
	});
	// First, or it would close the next one.
	$effect(() => {
		if (stepToExplain) return closeExplanation;
	});
	$effect(() => {
		if (stepToExplain) explainOnce(stepToExplain);
	});
	$effect(() => {
		if (!isOnScreen) return;
		document.addEventListener('paste', openPastedToolLink);
		return () => document.removeEventListener('paste', openPastedToolLink);
	});
	const title = $derived(TABS.find(tab => tab.id === shown)!.title());

	/** A tool is made in the tool editor, by talking: it begins there from
	 * nothing, under a name that holds its place until it has one. */
	async function openEditorForNewTool() {
		closeExplanation();
		const opened = await alertOnFailure(m.editor_open_failed(), () =>
			commands.createInEditor(m.editor_new_tool_name()),
		);
		if (opened) showEditor(opened);
	}
</script>

<!-- The tool menu goes with the page: in Material it has no backdrop, and
     + could open the editor under it. -->
<Page
	name="home"
	class="home"
	pageContent={false}
	data-testid="launcher-page"
	onPageAfterIn={() => (isOnScreen = true)}
	onPageBeforeOut={() => {
		isOnScreen = false;
		f7.popover.close('.tool-menu');
	}}
>
	<Navbar {title} transparent={!theme.ios}>
		{#if theme.ios && shown === 'tools'}
			<NavRight>
				<Link
					iconOnly
					onclick={openEditorForNewTool}
					data-testid="launcher-make"
					aria-label={m.launcher_make()}
				>
					<MdiIcon path={mdiPlus} size={28} />
				</Link>
			</NavRight>
		{/if}
	</Navbar>

	<Toolbar tabbar icons bottom class="home-tabbar">
		{#each TABS as tab (tab.id)}
			<Link
				tabLink="#home-{tab.id}"
				aria-label={tab.label()}
				title={tab.label()}
				tabLinkActive={tab.id === 'tools'}
				data-testid="home-tab-{tab.id}"
			>
				<i class="icon">
					<MdiIcon path={tab.icon} />
					{#if tab.id === 'notifications' && notificationsBadge > 0}
						<span
							class="badge color-red"
							data-testid="home-notifications-badge"
						>
							{notificationsBadge}
						</span>
					{/if}
				</i>
				<span class="tabbar-label">{tab.label()}</span>
			</Link>
		{/each}
	</Toolbar>

	<!-- Framework7's Fab calls its onclick three times for one tap, and
	     takes no other click handler. -->
	{#if !theme.ios && shown === 'tools'}
		<div class="fab fab-right-bottom" data-f7-slot="fixed">
			<a
				href="#create"
				onclick={event => {
					event.preventDefault();
					openEditorForNewTool();
				}}
				data-testid="launcher-make"
				aria-label={m.launcher_make()}
			>
				<MdiIcon path={mdiPlus} />
			</a>
		</div>
	{/if}

	<Tabs>
		{#each TABS as tab (tab.id)}
			<Tab
				id="home-{tab.id}"
				data-testid="{tab.id}-tab"
				class="page-content"
				tabActive={tab.id === 'tools'}
				onTabShow={() => (shown = tab.id)}
			>
				{#if tab.id === 'tools'}
					<ToolsTab
						isFirstToolLifted={isExplanationOnScreen('openAToolsMenu')}
					/>
				{:else if tab.id === 'notifications'}
					<div class="column">
						<NotificationsTab isShown={shown === 'notifications'} />
					</div>
				{:else}
					<div class="column"><SettingsTab /></div>
				{/if}
			</Tab>
		{/each}
	</Tabs>

	{#if isExplanationOnScreen('makeATool')}
		<LiftedHint
			about="launcher-make"
			corner={theme.ios ? undefined : 16}
			cardTestId="launcher-first-tool-hint"
			onclose={closeExplanation}
		>
			{#snippet card()}<p><b>{m.launcher_make_first()}</b></p>{/snippet}
		</LiftedHint>
	{:else if isExplanationOnScreen('openAToolsMenu') && tools.data?.[0]}
		<FirstToolHint tool={tools.data[0]} onclose={closeExplanation} />
	{/if}
</Page>

<style>
	/* The keyboard, up for a dialog, covers the tab bar rather than lifting it. */
	:global(.page.home) {
		--f7-safe-area-bottom: env(safe-area-inset-bottom, 0px);
	}

	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}

	/* On a wide screen the tabs go down the left side. */
	@media (min-width: 960px) {
		:global(.page.home) {
			--home-rail-width: 64px;
		}

		:global(.page.home .home-tabbar.toolbar) {
			top: 0;
			bottom: 0;
			left: 0;
			right: auto;
			width: var(--home-rail-width);
			height: auto;
		}

		:global(.page.home .home-tabbar .toolbar-inner) {
			flex-direction: column;
			justify-content: flex-start;
			gap: 8px;
			/* Level with the title, as a rail begins at the top. */
			padding-top: calc(var(--f7-safe-area-top) + 4px);
		}

		:global(.page.home .home-tabbar .tab-link) {
			flex: 0 0 56px;
			width: 100%;
		}

		/* The pill behind the shown one, inside the narrow rail. */
		:global(.md .page.home .home-tabbar i.icon::before) {
			width: 40px;
		}

		/* What is not a place of its own goes at the foot of the rail. */
		:global(.page.home .home-tabbar [data-testid='home-tab-settings']) {
			margin-block: auto 16px;
		}

		/* Icons only, as a Material 3 rail may be: each says its name on hover. */
		:global(.page.home .home-tabbar .tabbar-label) {
			display: none;
		}

		:global(.page.home .navbar) {
			left: var(--home-rail-width);
			width: auto;
			right: 0;
		}

		:global(.page.home .tabs .page-content) {
			padding-left: var(--home-rail-width);
			padding-bottom: var(--f7-safe-area-bottom);
		}

		/* Framework7 lifts it over a bottom tab bar, which is not there. */
		:global(.page.home .fab-right-bottom) {
			margin-bottom: 0;
		}
	}
</style>
