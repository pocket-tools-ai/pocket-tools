import { readOnly } from './__api.js';
import { askToRemoveDocument, renameDocument, titleOf } from './documents.js';
import { myId, nameOf, offerToIntroduceMyself } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { detailNavbarClass, emptyScreen, leaveIfStillHere } from './lib/screens.js';
import { showCarets } from './others-carets.js';
import { openSharedText } from './shared-text.js';
import { startTextEditor } from './text-editor.js';

const NOTHING_TO_FORMAT = { isWriting: false, canUndo: false, canRedo: false };

export async function DocumentPage(props, context) {
	const { $h, $f7, $el, $on, $ref, $theme, $onMounted, $onUpdated, $onBeforeUnmount } = context;
	let isGone = false;
	$onBeforeUnmount(() => (isGone = true));
	const documents = await follow(context, 'all-documents');
	const people = await follow(context, 'people');
	const sharedText = await openSharedText(props.document);
	const buttons = $ref(NOTHING_TO_FORMAT);

	const documentNow = () => documents.value.find(({ hash }) => hash === props.document);
	const find = selector => $el.value?.[0]?.querySelector(selector);

	// ---- The title ----

	// Touching it is enough to change it, and leaving it saves it. The field is
	// filled here and not as it is drawn, so that no redraw writes over what is
	// being typed.
	let isTitleUnsaved = false;
	let titleBeingSaved = null;

	function showTitle() {
		const field = find('#title');
		if (!field || !documentNow()) return;
		if (!isTitleUnsaved && field.value !== documentNow().title) field.value = documentNow().title;
		$f7.input.resizeTextarea(field);
	}

	const rememberTyped = () => (isTitleUnsaved = true);
	async function saveTitle() {
		const field = find('#title');
		const document = documentNow();
		if (!field || !document || !isTitleUnsaved) return;
		// Pasted, it may come in several lines.
		const textOf = ({ value }) => value.trim().replace(/\s+/g, ' ');
		const title = textOf(field);
		if (title === titleBeingSaved) return;
		if (!title || title === document.title) {
			isTitleUnsaved = false;
			return showTitle();
		}
		titleBeingSaved = title;
		const saved = await renameDocument(document.hash, title);
		titleBeingSaved = null;
		if (saved && textOf(field) === title) {
			isTitleUnsaved = false;
			showTitle();
		}
	}
	const goOnToText = event => {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		find('#text').focus();
	};

	// ---- The text ----

	const hasTextArrived = $ref(false);
	let editor;
	let othersCarets;

	function showButtons() {
		const now = { ...editor.formatNow(), canUndo: sharedText.canUndo(), canRedo: sharedText.canRedo() };
		if (JSON.stringify(now) !== JSON.stringify(buttons.value)) buttons.value = now;
	}

	// Once there is a page to put it in: a document may arrive after the link to it.
	function startEditor() {
		const element = find('#text');
		if (editor || !element) return;
		editor = startTextEditor({
			element,
			sharedText,
			onChange() {
				if (!hasTextArrived.value && sharedText.toDelta().length > 0) hasTextArrived.value = true;
				// While it starts, there are no others to show yet.
				if (!othersCarets) return;
				sharedText.showMyCaret(editor.caretNow());
				othersCarets.draw();
				showButtons();
			},
		});
		othersCarets = showCarets({ layer: find('#carets'), sharedText, editor, nameOf: person => nameOf(people.value, person) });
	}

	const saveIfHidden = () => document.hidden && sharedText.saveNow();
	document.addEventListener('visibilitychange', saveIfHidden);

	$onMounted(() => (startEditor(), showTitle()));
	$onUpdated(() => (startEditor(), showTitle()));
	$on('pageAfterIn', () => {
		if (!readOnly && documentNow()?.author === myId && !documentNow().title) find('#title').focus();
	});
	// Going back may take the field away before it loses the focus.
	$on('pageBeforeOut', saveTitle);
	function close() {
		document.removeEventListener('visibilitychange', saveIfHidden);
		editor?.stop();
		othersCarets?.stop();
		sharedText.close();
	}
	// It may have been left while it was still opening.
	if (isGone) close();
	else $onBeforeUnmount(close);

	// ---- What is drawn ----

	// The text keeps the focus, and the keyboard stays.
	const keepFocus = event => event.preventDefault();
	const button = ({ id, label, icons: [iosIcon, mdIcon], isOn, isUseful, onTap }) => $h`
		<a href="#" class=${`link icon-only ${isUseful ? '' : 'disabled'}`} id=${id} aria-label=${label} aria-pressed=${String(Boolean(isOn))}
			@mousedown=${keepFocus} @click.prevent=${onTap}>
			${$theme.ios ? $h`<i class="icon f7-icons">${iosIcon}</i>` : $h`<i class="icon material-icons">${mdIcon}</i>`}
		</a>`;

	const formatBar = ({ isWriting, line, bold, italic, canUndo, canRedo }) => $h`
		<div class="toolbar toolbar-bottom" id="format">
			<div class="toolbar-inner">
				<div class="toolbar-pane">
					${button({ id: 'undo', label: 'Desfés', icons: ['arrow_uturn_left', 'undo'], isUseful: canUndo, onTap: () => editor.undo() })}
					${button({ id: 'redo', label: 'Refés', icons: ['arrow_uturn_right', 'redo'], isUseful: canRedo, onTap: () => editor.redo() })}
					${button({ id: 'heading', label: 'Títol', icons: ['textformat_size', 'title'], isOn: line === 'heading', isUseful: isWriting, onTap: () => editor.toggleLine('heading') })}
					${button({ id: 'bold', label: 'Negreta', icons: ['bold', 'format_bold'], isOn: bold && line !== 'heading', isUseful: isWriting && line !== 'heading', onTap: () => editor.toggleStyle('bold') })}
					${button({ id: 'italic', label: 'Cursiva', icons: ['italic', 'format_italic'], isOn: italic, isUseful: isWriting, onTap: () => editor.toggleStyle('italic') })}
					${button({ id: 'bullet', label: 'Llista', icons: ['list_bullet', 'format_list_bulleted'], isOn: line === 'bullet', isUseful: isWriting, onTap: () => editor.toggleLine('bullet') })}
					${button({ id: 'todo', label: 'Llista de tasques', icons: ['checkmark_square', 'checklist'], isOn: line === 'todo', isUseful: isWriting, onTap: () => editor.toggleLine('todo') })}
				</div>
			</div>
		</div>`;

	const remove = document => askToRemoveDocument(document, () => leaveIfStillHere(context));

	return () => {
		const document = documentNow();
		return $h`
		<div class="page" data-name="document">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${document && titleOf(document)}</div>
					${document?.author === myId &&
					$h`<div class="right">
						<a href="#" class="link icon-only" id="remove" aria-label="Esborra" @click.prevent=${() => remove(document)}>
							<i class="icon f7-icons if-not-md">trash</i>
							<i class="icon material-icons md-only">delete</i>
						</a>
					</div>`}
				</div>
			</div>
			${document && !readOnly && formatBar(buttons.value)}
			<div class="page-content">
				${document
					? $h`<div key="document" @focusin=${offerToIntroduceMyself}>
							<div class="block-title block-title-large detail-title input">
								${readOnly
									? titleOf(document)
									: $h`<textarea class="resizable" id="title" rows="1" maxlength="200" enterkeyhint="next" placeholder="Sense títol" aria-label="Títol del document"
										@input=${rememberTyped} @keydown=${goOnToText} @blur=${saveTitle}></textarea>`}
							</div>
							<div class="text-editor text-editor-resizable">
								<div class="text-editor-content" id="text" role="textbox" aria-multiline="true" aria-label="Text del document"
									data-placeholder=${document.beginning && !hasTextArrived.value ? 'El text encara està arribant…' : 'Escriu aquí'}></div>
								<div id="carets"></div>
							</div>
						</div>`
					: emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Aquest document no hi és: l’han esborrat o encara no ha arribat.' })}
			</div>
		</div>`;
	};
}
