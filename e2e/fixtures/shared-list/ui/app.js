import { createOperation, manifest, me, offerApp, readOnly, showingRoute, topic } from './__api.js';
import { topicStores } from './lib/logs.js';

const { name } = await manifest();
document.title = name;

const myId = await me();
const itemsTopic = await topic('items');

// ---- What each type of topic works out from its operations ----

// The rules let only an item's author edit or remove it, so every operation
// that reaches the log can be applied. Items first: operations are in the
// order of their authors' clocks, and an edit from a phone whose clock is
// behind can come before the item it is about.
function itemsFrom(ops) {
	const byHash = new Map();
	for (const op of ops) {
		if (op.type === 'add-item') {
			byHash.set(op.hash, { hash: op.hash, author: op.author, text: op.payload.text.trim(), done: false });
		}
	}
	for (const op of ops) {
		const { payload } = op;
		if (op.type === 'edit-item') {
			const item = byHash.get(payload.item);
			if (item) item.text = payload.text.trim();
		} else if (op.type === 'check-item') {
			const item = byHash.get(payload.item);
			if (item) item.done = payload.done;
		} else if (op.type === 'remove-item') {
			byHash.delete(payload.item);
		}
	}
	return [...byHash.values()].sort((a, b) => a.done - b.done);
}

// The app keeps no names: each person sets theirs, and the latest one counts.
function namesFrom(ops) {
	const byAuthor = new Map();
	for (const op of ops) {
		if (op.type === 'set-name') byAuthor.set(op.author, op.payload.name.trim());
	}
	return byAuthor;
}

const itemsOf = topicStores('items', { items: itemsFrom, names: namesFrom });
// Each item's comments are a topic of their own, keyed by the item's hash.
const commentsOf = topicStores('comments', {
	comments: ops => ops.filter(op => op.type === 'add-comment'),
});

// ---- Writing ----

// The screen changes when the operation comes back through the log, not here.
async function write(topicId, opType, payload) {
	try {
		await createOperation(topicId, opType, payload);
		return true;
	} catch (error) {
		console.error(error);
		app.toast.show({ text: 'No s’ha pogut desar', closeTimeout: 2000 });
		return false;
	}
}

// Material's top app bar is the page's own ground until the page scrolls
// under it; iOS's bar is always there.
const navbarClass = $theme => ($theme.md ? 'navbar navbar-transparent' : 'navbar');

// ---- The list ----

async function CommentCount(props, context) {
	const { comments } = await commentsOf(context, props.item);
	return ({ $h }) => $h`<span class="badge">${comments.value.length}</span>`;
}

async function List(props, context) {
	const { $h, $f7, $theme } = context;
	const { items, names } = await itemsOf(context);

	const addedBy = item => {
		if (item.author === myId) return 'Ho has afegit tu';
		return `Ho ha afegit ${names.value.get(item.author) ?? 'algú'}`;
	};

	const check = async (item, event) => {
		const checkbox = event.target;
		if (!(await write(itemsTopic, 'check-item', { item: item.hash, done: checkbox.checked }))) {
			checkbox.checked = item.done;
		}
	};

	// A confirmation names what it does, in red where iOS shows a destructive
	// action so.
	const remove = item =>
		$f7.dialog
			.create({
				title: 'Esborrar-ho?',
				text: `Ningú més veurà «${item.text}».`,
				buttons: [
					{ text: 'Cancel·la' },
					{
						text: 'Esborra',
						color: 'red',
						onClick: () => write(itemsTopic, 'remove-item', { item: item.hash }),
					},
				],
			})
			.open();

	const askName = () =>
		$f7.dialog.prompt(
			'Els altres veuran aquest nom al costat del que afegeixis.',
			'El teu nom',
			value => {
				const name = value.trim().slice(0, 40);
				if (name.length > 0) write(itemsTopic, 'set-name', { name });
			},
			() => {},
			names.value.get(myId) ?? '',
		);

	const row = item => $h`
		<div class="item-content">
			<label class="item-checkbox item-checkbox-icon-start item-media">
				<input type="checkbox" checked=${item.done} @change=${event => check(item, event)} />
				<i class="icon icon-checkbox"></i>
			</label>
			<a href=${`/comments/${item.hash}/`} class="item-link item-inner comments-link">
				<div class="item-title">
					${item.text}
					<div class="item-footer">${addedBy(item)}</div>
				</div>
				<div class="item-after"><${CommentCount} item=${item.hash} /></div>
			</a>
		</div>`;

	// Only the author's rows have the swipeout: the rules refuse anyone else.
	const listItem = item =>
		item.author === myId
			? $h`
				<li class="swipeout" key=${item.hash}>
					<div class="swipeout-content">${row(item)}</div>
					<div class="swipeout-actions-right">
						<a href=${`/item/${item.hash}/edit/`} class="swipeout-close color-blue">Edita</a>
						<a href="#" class="swipeout-close color-red" @click.prevent=${() => remove(item)}>Esborra</a>
					</div>
				</li>`
			: $h`<li key=${item.hash}>${row(item)}</li>`;

	return () => $h`
		<div class="page" data-name="list">
			<div class=${navbarClass($theme)}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					<div class="right">
						<a href="/item/new/" class="link icon-only ios-only" aria-label="Afegeix">
							<i class="icon f7-icons">plus</i>
						</a>
						<a href="#" class="link" aria-label="El teu nom" @click.prevent=${askName}>
							<i class="icon f7-icons if-not-md">person_crop_circle</i>
							<i class="icon material-icons md-only">account_circle</i>
							<span id="my-name">${names.value.get(myId) ?? ''}</span>
						</a>
					</div>
				</div>
			</div>

			<!-- Material adds with a floating button; iOS, from its navigation bar. -->
			<div class="fab fab-right-bottom md-only">
				<a href="/item/new/" id="add-button" aria-label="Afegeix">
					<i class="icon material-icons">add</i>
				</a>
			</div>

			<div class="page-content">
				<div class="list list-strong inset list-dividers">
					<ul id="items">
						${items.value.map(listItem)}
					</ul>
				</div>
				${items.value.length === 0 &&
				$h`<div class="block block-strong inset text-align-center" id="empty">
					La llista és buida. Toca + per afegir-hi alguna cosa.
				</div>`}
			</div>
		</div>`;
}

// ---- Adding and editing: one popup, with its own address ----

async function ItemPopup(props, context) {
	const { $h, $f7router, $on, $theme } = context;
	const { items } = await itemsOf(context);
	const editing = items.value.find(item => item.hash === props.item) ?? null;
	// Worked out once: a redraw must never write over what is being typed.
	const textAtOpening = editing?.text ?? '';

	const save = async () => {
		const text = document.getElementById('item-text').value.trim();
		if (text.length === 0) return;
		const saved = editing
			? await write(itemsTopic, 'edit-item', { item: editing.hash, text })
			: await write(itemsTopic, 'add-item', { text });
		if (saved) $f7router.back();
	};

	$on('popupOpened', () => document.getElementById('item-text').focus());

	// Material saves with a floating button, iOS from its navigation bar, in
	// bold as its own sheets do.
	return () => $h`
		<div class="popup" id="item-popup">
			<div class="view">
				<div class="page">
					<div class=${navbarClass($theme)}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link popup-close" aria-label="Cancel·la">
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>
							</div>
							<div class="title">${editing ? 'Edita' : 'Afegeix'}</div>
							${$theme.ios &&
							$h`<div class="right">
								<a href="#" class="link" id="item-save" @click.prevent=${save}><b>Desa</b></a>
							</div>`}
						</div>
					</div>
					${$theme.md &&
					$h`<div class="fab fab-right-bottom">
						<a href="#" id="item-save" aria-label="Desa" @click.prevent=${save}>
							<i class="icon material-icons">check</i>
						</a>
					</div>`}
					<div class="page-content">
						<form class="list" @submit.prevent=${save}>
							<ul>
								<li class="item-content item-input">
									<div class="item-inner">
										<div class="item-input-wrap">
											<input id="item-text" type="text" maxlength="200" placeholder="Pomes" value=${textAtOpening} />
										</div>
									</div>
								</li>
							</ul>
						</form>
					</div>
				</div>
			</div>
		</div>`;
}

// ---- One item's comments: a page of its own ----

async function Comments(props, context) {
	const { $h, $f7, $theme } = context;
	const { items, names } = await itemsOf(context);
	const { comments, topicId } = await commentsOf(context, props.item);

	const add = () =>
		$f7.dialog.prompt('', 'Comentari', text => {
			const comment = text.trim().slice(0, 500);
			if (comment.length > 0) write(topicId, 'add-comment', { text: comment });
		});

	const nameOf = author => (author === myId ? 'tu' : (names.value.get(author) ?? 'algú'));

	return () => $h`
		<div class="page" data-name="comments">
			<div class=${navbarClass($theme)}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left">
						<a href="#" class="link back" aria-label="Enrere">
							<i class="icon icon-back"></i>
						</a>
					</div>
					<div class="title" id="comments-title">${items.value.find(item => item.hash === props.item)?.text ?? ''}</div>
					<div class="right">
						<a href="#" class="link" id="add-comment" aria-label="Comenta" @click.prevent=${add}>
							<span class="if-not-md">Comenta</span>
							<i class="icon material-icons md-only">add_comment</i>
						</a>
					</div>
				</div>
			</div>
			<div class="page-content">
				<div class="list list-strong inset list-dividers">
					<ul id="comments">
						${comments.value.map(
							comment => $h`
								<li key=${comment.hash}>
									<div class="item-content">
										<div class="item-inner">
											<div class="item-title">
												${comment.payload.text}
												<div class="item-footer">${nameOf(comment.author)}</div>
											</div>
										</div>
									</div>
								</li>`,
						)}
					</ul>
				</div>
			</div>
		</div>`;
}

const app = new Framework7({
	el: '#app',
	// The look chosen in the app, which it puts in the tool's address.
	theme: new URLSearchParams(location.search).get('theme') ?? 'auto',
	darkMode: 'auto',
	// Material's bar fills in as the page scrolls, without moving the page.
	navbar: { snapPageScrollToTransparentNavbar: false },
	// Framework7's own buttons, in the tool's language.
	dialog: { buttonOk: 'D’acord', buttonCancel: 'Cancel·la' },
	routes: [
		{ path: '/', component: List },
		{ path: '/item/new/', popup: { component: ItemPopup } },
		{ path: '/item/:item/edit/', popup: { component: ItemPopup } },
		{ path: '/comments/:item/', component: Comments },
	],
});

// The first screen is in: the loading screen goes.
app.once('pageInit', () => document.getElementById('loading')?.remove());

// Opened from its link on the web, where only looking is possible: a bar
// along the bottom of every page invites to download the app, as the app's
// own bars look, and tapping it offers the app.
if (readOnly) {
	const bar = document.createElement('div');
	bar.className = 'toolbar toolbar-bottom';
	bar.id = 'download-app';
	bar.innerHTML = `
		<div class="toolbar-inner justify-content-center">
			<a href="#" class="link">
				<i class="icon f7-icons if-not-md">arrow_down_circle</i>
				<i class="icon material-icons md-only">download</i>
				<span class="margin-left-half">Descarrega-la ara</span>
			</a>
		</div>`;
	bar.querySelector('a').addEventListener('click', event => {
		event.preventDefault();
		offerApp();
	});
	// Before the pages: Framework7 makes room for it under each of them.
	app.views.main.el.prepend(bar);
}

// Opened from one of its notifications, or from a link: at the route it
// named, once the first page is in. The router drops a move asked for while
// it still puts that one in.
const route = new URLSearchParams(location.search).get('route');
if (route) {
	app.once('pageInit', () => setTimeout(() => app.views.main.router.navigate(route)));
}
// A link to the tool opens where the person is.
// The path alone: the first page's address carries what the app put in it.
app.views.main.router.on('routeChanged', newRoute => showingRoute(newRoute.path));
