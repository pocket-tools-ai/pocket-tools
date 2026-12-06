<script lang="ts">
	import {
		Block,
		BlockTitle,
		Button,
		List,
		ListInput,
		ListItem,
		Navbar,
		Page,
		Preloader,
	} from 'framework7-svelte';

	import appIcon from '../../../toolkit/templates/app/icon.svg';
	import gameIcon from '../../../toolkit/templates/game/icon.svg';
	import pageIcon from '../../../toolkit/templates/page/icon.svg';
	import { TEMPLATES, type Template } from '../lib/backend';
	import { backend } from '../lib/backend';
	import { onInputValue } from '../lib/input';
	import { m } from '../lib/paraglide/messages.js';

	let {
		f7router,
	}: {
		f7router: {
			navigate: (url: string, options?: object) => void;
			back: () => void;
		};
	} = $props();

	type Step = 'template' | 'name' | 'purpose' | 'working';

	let step = $state<Step>('template');
	let template = $state<Template>('app');
	let name = $state('');
	let purpose = $state('');

	const templateTexts: Record<
		Template,
		{ title: () => string; description: () => string }
	> = {
		app: { title: m.template_app, description: m.template_app_description },
		game: { title: m.template_game, description: m.template_game_description },
		page: { title: m.template_page, description: m.template_page_description },
	};

	const templateIcons: Record<Template, string> = {
		app: appIcon,
		game: gameIcon,
		page: pageIcon,
	};

	function pickTemplate(picked: Template) {
		template = picked;
		step = 'name';
	}

	function stepBack() {
		if (step === 'template') f7router.back();
		if (step === 'name') step = 'template';
		if (step === 'purpose') step = 'name';
	}

	async function createTool() {
		step = 'working';
		const tool = await backend.createTool({
			template,
			name: name.trim(),
			purpose: purpose.trim(),
		});
		f7router.navigate(`/obrador/${tool.id}/`, { reloadCurrent: true });
	}
</script>

<Page name="create" data-testid="create-page">
	<Navbar title={m.create_title()}>
		{#snippet left()}
			{#if step !== 'working'}
				<Button onclick={stepBack} data-testid="create-back">{m.back()}</Button>
			{/if}
		{/snippet}
	</Navbar>

	{#if step === 'template'}
		<BlockTitle large>{m.create_template_question()}</BlockTitle>
		<List strong inset mediaList>
			{#each TEMPLATES as option (option)}
				<ListItem
					link="#"
					title={templateTexts[option].title()}
					text={templateTexts[option].description()}
					onclick={() => pickTemplate(option)}
					data-testid={`create-template-${option}`}
				>
					{#snippet media()}
						<img class="template-icon" src={templateIcons[option]} alt="" />
					{/snippet}
				</ListItem>
			{/each}
		</List>
	{:else if step === 'name'}
		<BlockTitle large>{m.create_name_question()}</BlockTitle>
		<List strong inset>
			<ListInput
				type="text"
				placeholder={m.create_name_placeholder()}
				value={name}
				oninput={onInputValue(value => (name = value))}
				inputId="create-name"
			/>
		</List>
		<Block>
			<Button
				large
				fill
				disabled={name.trim().length === 0}
				onclick={() => (step = 'purpose')}
				data-testid="create-next"
			>
				{m.next()}
			</Button>
		</Block>
	{:else if step === 'purpose'}
		<BlockTitle large>{m.create_purpose_question()}</BlockTitle>
		<List strong inset>
			<ListInput
				type="textarea"
				placeholder={m.create_purpose_placeholder()}
				value={purpose}
				oninput={onInputValue(value => (purpose = value))}
				inputId="create-purpose"
			/>
		</List>
		<Block>
			<Button
				large
				fill
				disabled={purpose.trim().length === 0}
				onclick={createTool}
				data-testid="create-submit"
			>
				{m.create_submit()}
			</Button>
		</Block>
	{:else}
		<div class="working" data-testid="create-working">
			<Preloader size={44} />
			<p>{m.create_working()}</p>
		</div>
	{/if}
</Page>

<style>
	.template-icon {
		width: 48px;
		height: 48px;
		border-radius: 12px;
	}

	.working {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 16px;
		margin-block-start: 30vh;
	}
</style>
