<script lang="ts">
	import {
		BlockFooter,
		List,
		ListInput,
		Page,
		f7,
		theme,
	} from 'framework7-svelte';

	import FullScreenDialogBar from '../lib/FullScreenDialogBar.svelte';
	import { toast } from '../lib/dialogs';
	import { sendFeedback } from '../lib/error-reports';
	import { m } from '../lib/paraglide/messages.js';

	let message = $state('');
	let sending = $state(false);
	const canSendNow = $derived(message.trim() !== '' && !sending);

	async function send() {
		if (!canSendNow) return;
		sending = true;
		try {
			const outcome = await sendFeedback(message.trim());
			toast(outcome === 'sent' ? m.feedback_sent() : m.feedback_queued());
			const { router } = f7.views.main;
			// They may have left while it was being sent.
			if (router.currentRoute.path === '/help/feedback/') router.back();
		} catch (error) {
			console.error('Could not send the feedback', error);
			toast(m.feedback_failed());
			sending = false;
		}
	}
</script>

<Page name="feedback" data-testid="feedback-page">
	<FullScreenDialogBar
		title={m.feedback_title()}
		actionLabel={m.editor_send()}
		canAct={canSendNow}
		onAct={send}
		hasChanges={message.trim() !== ''}
		actionTestId="feedback-send"
	/>

	<div class="column">
		<List insetIos strongIos>
			<ListInput
				type="textarea"
				resizable
				placeholder={m.feedback_placeholder()}
				value={message}
				onInput={(event: Event) =>
					(message = (event.target as HTMLTextAreaElement).value)}
				data-testid="feedback-message"
			/>
		</List>
		<BlockFooter>{m.feedback_log_explanation()}</BlockFooter>
	</div>
</Page>

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}
</style>
