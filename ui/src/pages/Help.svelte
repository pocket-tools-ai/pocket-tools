<script lang="ts">
	import { List, ListItem, Navbar, Page, theme } from 'framework7-svelte';

	import { m } from '../lib/paraglide/messages.js';
</script>

<Page name="help" data-testid="help-page">
	<Navbar title={m.help_title()} backLink transparent={!theme.ios} />
	<div class="column">
		<List insetIos strongIos>
			<ListItem
				link="/help/feedback/"
				title={m.feedback_title()}
				data-testid="help-feedback"
			/>
		</List>
	</div>
</Page>

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}
</style>
