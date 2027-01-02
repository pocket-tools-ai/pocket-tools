// The page's text, where the browser edits and Loro is told. Whatever changes it,
// a finger, a keyboard, its corrector or a button of ours, changes the page first,
// and then `takeFromPage` reads it whole. So no key has to be understood, which on
// Android say nothing of what they do. What others write goes the other way.
import { offerApp, readOnly } from './__api.js';
import { deltaOnPage, drawLines, lengthOnPage } from './lines.js';

const isList = line => ['bullet', 'todo', 'done'].includes(line);

export function startTextEditor({ element, sharedText, onChange }) {
	let isComposing = false;

	// ---- Where the caret is ----

	function positionAt(node, offset) {
		const before = document.createRange();
		before.setStart(element, 0);
		before.setEnd(node, offset);
		return lengthOnPage(before.cloneContents());
	}

	function pointAt(position) {
		let left = position;
		for (const line of element.children) {
			if (left <= line.textContent.length) {
				const texts = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
				while (texts.nextNode()) {
					if (left <= texts.currentNode.length) return [texts.currentNode, left];
					left -= texts.currentNode.length;
				}
				return [line, 0];
			}
			left -= line.textContent.length + 1;
		}
		return [element, element.childNodes.length];
	}

	/** `null` when the person is not writing here. */
	function selectionNow() {
		const { anchorNode, anchorOffset, focusNode, focusOffset } = document.getSelection();
		if (document.activeElement !== element || !element.contains(anchorNode) || !element.contains(focusNode)) return null;
		return { anchor: positionAt(anchorNode, anchorOffset), focus: positionAt(focusNode, focusOffset) };
	}

	const select = (anchor, focus = anchor) =>
		document.getSelection().setBaseAndExtent(...pointAt(anchor), ...pointAt(focus));

	// ---- From the page to the text ----

	function takeFromPage() {
		const selection = selectionNow();
		const delta = deltaOnPage(element);
		sharedText.makeItBe(delta, selection?.focus ?? 0);
		// The page is left as a keyboard has it while it composes a word there.
		if (!isComposing && drawLines(element, sharedText.toDelta()) && selection) select(selection.anchor, selection.focus);
		onChange();
	}

	// ---- From the text to the page ----

	function takeWhatOthersWrote() {
		if (isComposing) return;
		const selection = selectionNow();
		const anchor = selection && sharedText.cursorAt(selection.anchor);
		const focus = selection && sharedText.cursorAt(selection.focus);
		sharedText.takeWhatArrived();
		if (drawLines(element, sharedText.toDelta()) && selection) select(sharedText.positionOf(anchor), sharedText.positionOf(focus));
		onChange();
	}

	function goBackTo(cursor) {
		drawLines(element, sharedText.toDelta());
		if (document.activeElement === element) select(sharedText.positionOf(cursor));
		onChange();
	}
	const undo = () => sharedText.canUndo() && goBackTo(sharedText.undo());
	const redo = () => sharedText.canRedo() && goBackTo(sharedText.redo());

	// ---- What the browser would do otherwise ----

	const linesSelected = () => {
		if (!selectionNow()) return [];
		const range = document.getSelection().getRangeAt(0);
		return [...element.children].filter(line => range.intersectsNode(line));
	};

	// A browser makes the new line as the one it comes from.
	function tidyNewLine() {
		const [line] = linesSelected();
		const previous = line?.previousElementSibling;
		if (!previous) return;
		const isEmpty = !line.textContent;
		const wasEmpty = !previous.textContent;
		if (line.dataset.line === 'heading') delete (wasEmpty ? previous : line).dataset.line;
		if (line.dataset.line === 'done') line.dataset.line = 'todo';
		// Enter on an item with nothing in it ends the list.
		if (isEmpty && wasEmpty && isList(line.dataset.line)) {
			previous.remove();
			delete line.dataset.line;
		}
	}

	function endLineFormat() {
		const [line, ...others] = linesSelected();
		const { isCollapsed, anchorNode, anchorOffset } = document.getSelection();
		if (!line?.dataset.line || others.length > 0 || !isCollapsed) return false;
		if (positionAt(anchorNode, anchorOffset) !== positionAt(line, 0)) return false;
		delete line.dataset.line;
		takeFromPage();
		return true;
	}

	const INSTEAD = {
		historyUndo: undo,
		historyRedo: redo,
		insertLineBreak: () => document.execCommand('insertParagraph'),
	};

	function beforeInput(event) {
		const { inputType } = event;
		const isUnknownFormat = /^(format|insertOrdered|insertUnordered)/.test(inputType) && !['formatBold', 'formatItalic'].includes(inputType);
		if (INSTEAD[inputType] || isUnknownFormat) {
			event.preventDefault();
			INSTEAD[inputType]?.();
		}
		if (inputType === 'deleteContentBackward' && event.cancelable && endLineFormat()) event.preventDefault();
	}

	function takeInput({ inputType }) {
		if (inputType === 'insertParagraph') tidyNewLine();
		takeFromPage();
	}

	function undoWithKeys(event) {
		if (!(event.ctrlKey || event.metaKey) || !['z', 'y'].includes(event.key.toLowerCase())) return;
		event.preventDefault();
		if (event.key.toLowerCase() === 'y' || event.shiftKey) redo();
		else undo();
	}

	function pasteText(event) {
		event.preventDefault();
		const selection = selectionNow();
		const pasted = event.clipboardData.getData('text/plain').replace(/\r\n?/g, '\n');
		if (!pasted || !selection) return;
		const from = Math.min(selection.anchor, selection.focus);
		sharedText.insert(from, Math.abs(selection.anchor - selection.focus), pasted);
		goBackTo(sharedText.cursorAt(from + pasted.length));
	}

	// Android's keyboards compose nearly every word, and what others write waits
	// for its end. The last `input` may come after it.
	const startComposing = () => (isComposing = true);
	const endComposing = () =>
		setTimeout(() => {
			isComposing = false;
			takeFromPage();
			takeWhatOthersWrote();
		});

	const boxAt = ({ target, clientX }) => {
		const line = target.closest?.('[data-line=todo], [data-line=done]');
		return line && clientX < line.getBoundingClientRect().left + parseFloat(getComputedStyle(line).paddingLeft) ? line : null;
	};
	// Ticking is not writing: no keyboard comes up.
	const keepFocusFromBoxes = event => boxAt(event) && event.preventDefault();
	function tick(event) {
		const line = boxAt(event);
		if (!line) return;
		if (readOnly) return offerApp();
		line.dataset.line = line.dataset.line === 'done' ? 'todo' : 'done';
		takeFromPage();
	}

	// ---- The buttons ----

	function formatNow() {
		const lines = linesSelected();
		return {
			isWriting: lines.length > 0,
			line: lines[0]?.dataset.line === 'done' ? 'todo' : lines[0]?.dataset.line,
			bold: lines.length > 0 && document.queryCommandState('bold'),
			italic: lines.length > 0 && document.queryCommandState('italic'),
		};
	}

	// The browser's own way also works with nothing selected, for what is typed next.
	function toggleStyle(style) {
		document.execCommand(style);
		onChange();
	}

	function toggleLine(kind) {
		const isAlready = formatNow().line === kind;
		for (const line of linesSelected()) {
			if (isAlready) delete line.dataset.line;
			else line.dataset.line = kind;
		}
		takeFromPage();
	}

	const listeners = {
		beforeinput: beforeInput,
		input: takeInput,
		keydown: undoWithKeys,
		paste: pasteText,
		drop: event => event.preventDefault(),
		compositionstart: startComposing,
		compositionend: endComposing,
		mousedown: keepFocusFromBoxes,
		click: tick,
		blur: onChange,
	};
	for (const [event, listener] of Object.entries(listeners)) element.addEventListener(event, listener);
	document.addEventListener('selectionchange', onChange);
	element.contentEditable = String(!readOnly);
	drawLines(element, sharedText.toDelta());
	sharedText.whenOthersWrite(takeWhatOthersWrote);

	return {
		formatNow,
		toggleStyle,
		toggleLine,
		undo,
		redo,
		pointAt,
		/** Where it ends if several letters are selected. `null` when the person is not writing. */
		caretNow: () => selectionNow()?.focus ?? null,
		stop: () => document.removeEventListener('selectionchange', onChange),
	};
}
