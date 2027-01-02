/** Something new of which only a line has to be said: `id`, `title`, `label()`, `example` and `save(text)`. */
import { confirmDiscard } from './lib/screens.js';

export function oneLineForm({ $h, $f7router, $on, $ref, $theme, $onBeforeUnmount }, { id, title, label, example, maxlength, save }) {
	const text = $ref('');
	const saving = $ref(false);
	const canSave = () => text.value.trim().length > 0 && !saving.value;

	// Once: cancelling while it is being saved asks for both, and the second
	// would close the page behind.
	let left = false;
	const leave = () => {
		if (!left) $f7router.back();
		left = true;
	};
	$onBeforeUnmount(() => (left = true));

	const saveAndLeave = async () => {
		if (!canSave()) return;
		saving.value = true;
		const isSaved = await save(text.value.trim());
		saving.value = false;
		if (isSaved) leave();
	};

	const cancel = () => {
		if (!text.value.trim()) return leave();
		confirmDiscard(leave);
	};

	const focus = () => document.getElementById('new-text')?.focus();
	$on('popupOpened', focus);
	$on('sheetOpened', focus);

	// Touching outside the sheet leaves it, as Android does, but asks first if
	// something was typed.
	const touchedOutside = ({ target }) => target.classList.contains('sheet-backdrop') && cancel();
	document.addEventListener('click', touchedOutside);
	$onBeforeUnmount(() => document.removeEventListener('click', touchedOutside));

	const input = () => $h`
		<div class="item-title item-label">${label()}</div>
		<div class="item-input-wrap">
			<input id="new-text" type="text" maxlength=${maxlength} placeholder=${$theme.md ? title : example} aria-label=${title}
				@input=${event => (text.value = event.target.value)} />
		</div>`;

	// One line is little for a whole screen: on Android it is a sheet over the
	// keyboard.
	const sheet = () => $h`
		<div class="sheet-modal" id=${id} style="height: auto" data-close-by-backdrop-click="false" data-close-by-outside-click="false">
			<div class="sheet-modal-inner">
				<form class="list margin-vertical" @submit.prevent=${saveAndLeave}>
					<ul><li class="item-content item-input"><div class="item-inner">${input()}</div></li></ul>
				</form>
				<div class="sheet-buttons display-flex justify-content-flex-end padding-horizontal">
					<a href="#" class="button" id="new-cancel" @click.prevent=${cancel}>Cancel·la</a>
					<a href="#" class=${`button ${canSave() ? '' : 'disabled'}`} id="new-save" @click.prevent=${saveAndLeave}>Desa</a>
				</div>
			</div>
		</div>`;

	const popup = () => $h`
		<div class="popup" id=${id}>
			<div class="view"><div class="page">
				<div class="navbar">
					<div class="navbar-bg"></div>
					<div class="navbar-inner">
						<div class="left"><a href="#" class="link" id="new-cancel" @click.prevent=${cancel}>Cancel·la</a></div>
						<div class="title">${title}</div>
						<div class="right"><a href="#" class=${`link ${canSave() ? '' : 'disabled'}`} id="new-save" @click.prevent=${saveAndLeave}><b>Desa</b></a></div>
					</div>
				</div>
				<div class="page-content">
					<form class="list list-strong inset" @submit.prevent=${saveAndLeave}>
						<ul><li class="item-content item-input"><div class="item-inner">${input()}</div></li></ul>
					</form>
				</div>
			</div></div>
		</div>`;

	return $theme.md ? sheet : popup;
}
