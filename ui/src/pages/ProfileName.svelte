<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		Button,
		List,
		ListInput,
		Navbar,
		Page,
		f7,
		theme,
	} from 'framework7-svelte';

	import { aboveKeyboard } from '../lib/above-keyboard';
	import { alertOnFailure } from '../lib/dialogs';
	import { m } from '../lib/paraglide/messages.js';
	import {
		NAME_MAX_LENGTH,
		identityQueries,
		saveIdentity,
	} from '../lib/queries/identity';

	const savedName = createQuery(() => identityQueries.name());
	let typedName = $state<string>();
	const name = $derived(typedName ?? savedName.data ?? '');
	let saving = $state(false);
	const canSave = $derived(
		name.trim() !== '' && name.trim() !== savedName.data && !saving,
	);

	async function save() {
		if (!canSave) return;
		saving = true;
		const isSaved = await alertOnFailure(m.identity_save_failed(), async () => {
			await saveIdentity({ name: name.trim() });
			return true;
		});
		saving = false;
		const { router } = f7.views.main;
		// They may have left while it was being saved.
		const isStillHere = router.currentRoute.path === '/profile/name/';
		if (isSaved && isStillHere) router.back();
	}
</script>

<!-- The name alone, as WhatsApp changes it: the button that saves it goes
     up with the keyboard. -->
<Page
	name="profile-name"
	data-testid="profile-name-page"
	onPageAfterIn={() =>
		document
			.querySelector<HTMLInputElement>('.page-current input[name="name"]')
			?.focus()}
>
	<Navbar title={m.identity_name()} backLink transparent={!theme.ios} />

	<div class="column">
		<List
			form
			strongIos
			insetIos
			onSubmit={(event: SubmitEvent) => {
				event.preventDefault();
				save();
			}}
		>
			<ListInput
				type="text"
				name="name"
				label={m.identity_name_placeholder()}
				autocomplete="name"
				maxlength={NAME_MAX_LENGTH}
				value={name}
				onInput={(event: Event) =>
					(typedName = (event.target as HTMLInputElement).value)}
			/>
		</List>
		<div class="count">{name.length}/{NAME_MAX_LENGTH}</div>

		<div class="actions" use:aboveKeyboard>
			<Block>
				<Button
					fill
					round
					large
					disabled={!canSave}
					onClick={save}
					data-testid="profile-name-save"
				>
					{m.identity_save()}
				</Button>
			</Block>
		</div>
	</div>
</Page>

<style>
	.column {
		max-width: 480px;
		margin-inline: auto;
		min-height: 100%;
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		padding-bottom: var(--keyboard-safe-bottom, 0px);
	}

	.actions {
		margin-top: auto;
	}

	/* Under the field, at its end, as Material counts. */
	.count {
		margin: calc(4px - var(--f7-list-margin-vertical))
			calc(var(--f7-list-item-padding-horizontal) + 16px) 0;
		text-align: end;
		font-size: 12px;
		color: var(--f7-block-footer-text-color);
	}
</style>
