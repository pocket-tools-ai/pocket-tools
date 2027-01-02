import { manifest, mutate, readOnly } from './__api.js';
import { bringInFromTheOriginal } from './bring-in.js';
import { DocumentPage } from './document-page.js';
import { askToRemoveDocument, titleOf } from './documents.js';
import { myId, offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, firstNavbarClass, sayItWasNotSaved, startApp } from './lib/screens.js';

const { name } = await manifest();
document.title = name;

async function List(props, context) {
	const { $h, $f7router, $ref, $theme } = context;
	const documents = await follow(context, 'all-documents');
	const adding = $ref(false);

	const add = async () => {
		if (adding.value) return;
		adding.value = true;
		await offerToIntroduceMyself();
		try {
			const added = await mutate('add-document');
			$f7router.navigate(`/document/${added}/`);
		} catch (error) {
			sayItWasNotSaved(error);
		}
		adding.value = false;
	};

	const row = document => $h`
		<a href=${`/document/${document.hash}/`} class="item-link item-content">
			<div class="item-inner">
				<div class="item-title-row"><div class="item-title">${titleOf(document)}</div></div>
				<div class="item-text">${document.beginning || 'Encara no hi ha res escrit'}</div>
			</div>
		</a>`;

	// Only the author's rows have the swipeout: the rules refuse anyone else.
	// The document's own page offers the same, for who does not know to swipe.
	const listItem = document =>
		$theme.ios && document.author === myId
			? $h`
				<li class="swipeout" key=${document.hash}>
					<div class="swipeout-content">${row(document)}</div>
					<div class="swipeout-actions-right">
						<a href="#" class="swipeout-close color-red" @click.prevent=${() => askToRemoveDocument(document)}>Esborra</a>
					</div>
				</li>`
			: $h`<li key=${document.hash}>${row(document)}</li>`;

	return () => $h`
		<div class="page" data-name="list">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="#" class="link icon-only" id="add-button" aria-label="Afegeix" @click.prevent=${add}><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="#" id="add-button" aria-label="Afegeix" @click.prevent=${add}><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${documents.value.length > 0
					? $h`<div class=${`list media-list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul id="documents">${documents.value.map(listItem)}</ul></div>`
					: emptyScreen($h, { id: 'empty', iosIcon: 'doc_text', mdIcon: 'description', text: readOnly ? 'No hi ha cap document.' : 'No hi ha cap document. Toca + per començar-ne un.' })}
			</div>
		</div>`;
}

startApp({
	colors: { primary: '#a16207' },
	routes: [
		{ path: '/', component: List },
		{ path: '/document/:document/', component: DocumentPage },
	],
});

bringInFromTheOriginal();
refreshMyProfile();
