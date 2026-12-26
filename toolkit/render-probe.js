/* global window, document, console, getComputedStyle, setTimeout, NodeFilter */
// Runs first in a tool's page when the tool editor's check renders a draft.
// The app can't reach into the sandboxed frame, so the page tells it: what
// went wrong while it loaded, and once it settled, what is on screen.
(() => {
	const SETTLE_MS = 1000;
	// Past this the page is measured as it is, loaded or not.
	const GIVE_UP_MS = 7000;
	const MAX_ERRORS = 30;
	const MAX_LAYOUT = 30;
	const MAX_OUTLINE = 80;
	const MAX_TEXT = 40;
	const MIN_TAP_PX = 32;
	// Text is looked at this often along its line, for anything drawn over
	// it, up to so many looks in all, so a long page stays quick to measure.
	const SAMPLE_EVERY_PX = 12;
	const MAX_LOOKS = 4000;
	const TAPPABLE =
		'a[href], button, label, input:not([type=hidden]), select, textarea, [role=button], [onclick], .link, .button, .item-link, .fab > a, .chip-delete';

	const BARS = '.navbar, .toolbar, .subnavbar';

	const errors = [];
	let sent = false;

	const short = (text, max = MAX_TEXT) => {
		const plain = String(text).replace(/\s+/g, ' ').trim();
		return plain.length > max ? `${plain.slice(0, max)}…` : plain;
	};

	// A file as whoever changes the tool knows it: the page's files are in
	// ui/, and the app serves a render's in a folder of its own,
	// wherever it serves tools from: the one this page is at the top of.
	const folder = new URL('.', window.location.href).href;
	function pathInTool(url) {
		const asked = String(url ?? '');
		const [file] = asked.split(/[?#]/);
		const isInFolder = file.startsWith(folder) && file !== folder;
		return isInFolder ? `ui/${file.slice(folder.length)}` : asked;
	}

	// The browser gives a tool storage of its own, where its data would work here
	// and reach nobody else.
	for (const storage of ['localStorage', 'sessionStorage', 'indexedDB']) {
		Object.defineProperty(window, storage, {
			get() {
				throw new Error(
					`a tool keeps nothing in ${storage}: it stays on one device and can be lost. Its data goes in operations`,
				);
			},
		});
	}

	function noteError(kind, message, at = '') {
		if (errors.length < MAX_ERRORS) {
			errors.push({ kind, at, message: short(message, 300) });
		}
	}

	function asText(value) {
		if (value instanceof Error) return value.stack || String(value);
		if (typeof value === 'string') return value;
		try {
			return JSON.stringify(value);
		} catch {
			return String(value);
		}
	}

	window.addEventListener(
		'error',
		event => {
			const failed = event.target;
			// A resource that failed to load: it fires on the element, and
			// reaches the window only while capturing.
			if (failed && failed !== window && failed.tagName) {
				const url = failed.src || failed.href || '';
				noteError(
					'resource-failed',
					`${failed.tagName.toLowerCase()} could not load ${pathInTool(url)}`,
					pathInTool(url),
				);
				return;
			}
			const at = event.filename
				? `${pathInTool(event.filename)}:${event.lineno}`
				: '';
			noteError(
				'uncaught-exception',
				event.error ? asText(event.error) : event.message,
				at,
			);
		},
		true,
	);
	window.addEventListener('unhandledrejection', event => {
		noteError('unhandled-rejection', asText(event.reason));
	});
	const consoleError = console.error.bind(console);
	console.error = (...args) => {
		noteError('console-error', args.map(asText).join(' '));
		consoleError(...args);
	};

	function describe(element, withParent = true) {
		let name = element.tagName.toLowerCase();
		if (element.id) name += `#${element.id}`;
		const classes = [...element.classList].slice(0, 2);
		if (classes.length > 0) name += `.${classes.join('.')}`;
		// A bare tag says little: its parent tells which one.
		const parent = element.parentElement;
		if (
			name === element.tagName.toLowerCase() &&
			withParent &&
			parent &&
			parent !== document.body
		) {
			return `${describe(parent, false)} > ${name}`;
		}
		return name;
	}

	function isShown(element) {
		if (element.checkVisibility) {
			return element.checkVisibility({
				opacityProperty: true,
				visibilityProperty: true,
			});
		}
		const style = getComputedStyle(element);
		return style.visibility !== 'hidden' && Number(style.opacity) > 0;
	}

	function canScroll(element) {
		for (let up = element.parentElement; up; up = up.parentElement) {
			const overflowY = getComputedStyle(up).overflowY;
			if (
				(overflowY === 'auto' || overflowY === 'scroll') &&
				up.scrollHeight > up.clientHeight + 1
			) {
				return true;
			}
		}
		return false;
	}

	function ownText(element) {
		let text = '';
		for (const node of element.childNodes) {
			if (node.nodeType === 3) text += node.textContent;
		}
		return text.replace(/\s+/g, ' ').trim();
	}

	function measure() {
		const width = document.documentElement.clientWidth || window.innerWidth;
		const height = window.innerHeight;
		const layout = [];
		const noted = new Set();
		const note = (kind, at, message) => {
			const key = `${kind} ${at} ${message}`;
			if (layout.length < MAX_LAYOUT && !noted.has(key)) {
				noted.add(key);
				layout.push({ kind, at, message });
			}
		};
		const onScreen = box =>
			box.width >= 1 &&
			box.height >= 1 &&
			box.bottom > 0 &&
			box.right > 0 &&
			box.top < height &&
			box.left < width;

		const shown = [];
		for (const element of document.body?.querySelectorAll('*') ?? []) {
			if (element.tagName === 'SCRIPT' || element.tagName === 'STYLE') continue;
			const box = element.getBoundingClientRect();
			if (onScreen(box) && isShown(element)) shown.push({ element, box });
		}

		// A page that scrolls sideways has something wider than the screen.
		const scrollers = [document.documentElement, document.body];
		for (const { element } of shown) {
			const overflowY = getComputedStyle(element).overflowY;
			if (overflowY === 'auto' || overflowY === 'scroll')
				scrollers.push(element);
		}
		for (const scroller of scrollers) {
			if (!scroller || scroller.scrollWidth <= scroller.clientWidth + 1)
				continue;
			const edge = Math.min(width, scroller.getBoundingClientRect().right);
			const widest = shown.find(
				({ element, box }) =>
					scroller.contains(element) &&
					element !== scroller &&
					box.right > edge + 1 &&
					!(element.parentElement?.getBoundingClientRect().right > edge + 1),
			);
			const culprit = widest ? describe(widest.element) : describe(scroller);
			note(
				'wider-than-screen',
				culprit,
				`${culprit} reaches past the ${Math.round(edge)}px-wide screen, so the page scrolls sideways`,
			);
		}

		// Text whose own box is wider or taller than what shows of it.
		for (const { element } of shown) {
			const text = ownText(element);
			if (!text) continue;
			const style = getComputedStyle(element);
			const cutX =
				style.overflowX !== 'visible' &&
				style.overflowX !== 'auto' &&
				style.overflowX !== 'scroll' &&
				element.scrollWidth > element.clientWidth + 1;
			const cutY =
				style.overflowY === 'hidden' &&
				element.scrollHeight > element.clientHeight + 1;
			if (cutX || cutY) {
				note(
					'clipped-text',
					describe(element),
					`"${short(text)}" is cut short: ${describe(element)} is too ${cutX ? 'narrow' : 'short'} for it`,
				);
			}
		}

		// Text that something else is drawn over, where it is on screen now.
		const range = document.createRange();
		const walker = document.createTreeWalker(
			document.body ?? document.documentElement,
			NodeFilter.SHOW_TEXT,
		);
		let looks = 0;
		for (let node = walker.nextNode(); node; node = walker.nextNode()) {
			const owner = node.parentElement;
			if (!owner || !node.textContent.trim() || !isShown(owner)) continue;
			range.selectNodeContents(node);
			for (const box of range.getClientRects()) {
				if (!onScreen(box)) continue;
				const y = box.top + box.height / 2;
				const xs = [box.right - 2];
				for (let x = box.left + 2; x < box.right - 2; x += SAMPLE_EVERY_PX) {
					xs.push(x);
				}
				for (const x of xs) {
					if (x < 0 || x >= width || y < 0 || y >= height) continue;
					if (++looks > MAX_LOOKS) break;
					const over = document.elementFromPoint(x, y);
					if (!over || owner.contains(over) || over.contains(owner)) continue;
					const coverer = over.closest(TAPPABLE) ?? over;
					// A list scrolls out from under the bars: that is how they work.
					if (over.closest(BARS) && canScroll(owner)) break;
					note(
						'covers-text',
						describe(coverer),
						`${describe(coverer)} is drawn over "${short(node.textContent)}" in ${describe(owner)}`,
					);
					break;
				}
			}
		}

		// What a finger must hit: the outermost of what can be tapped.
		for (const { element, box } of shown) {
			if (!element.matches(TAPPABLE)) continue;
			if (element.parentElement?.closest(TAPPABLE)) continue;
			if (box.width < MIN_TAP_PX || box.height < MIN_TAP_PX) {
				note(
					'small-tap-target',
					describe(element),
					`${describe(element)} is ${Math.round(box.width)}×${Math.round(box.height)}px, under ${MIN_TAP_PX}px to tap`,
				);
			}
		}

		const outline = [];
		for (const { element, box } of shown) {
			if (outline.length >= MAX_OUTLINE) break;
			const tag = element.tagName;
			const text =
				ownText(element) ||
				element.getAttribute('placeholder') ||
				element.getAttribute('aria-label') ||
				element.getAttribute('alt') ||
				'';
			const worthNaming =
				text ||
				element.matches(TAPPABLE) ||
				[
					'IMG',
					'SVG',
					'CANVAS',
					'VIDEO',
					'INPUT',
					'SELECT',
					'TEXTAREA',
				].includes(tag.toUpperCase());
			if (!worthNaming) continue;
			const where = `${Math.round(box.left)},${Math.round(box.top)} ${Math.round(box.width)}×${Math.round(box.height)}`;
			outline.push(
				`${describe(element)} ${where}${text ? ` "${short(text)}"` : ''}`,
			);
		}

		return { errors, layout, outline };
	}

	function send() {
		if (sent) return;
		sent = true;
		let report;
		try {
			report = measure();
		} catch (error) {
			report = {
				errors,
				layout: [],
				outline: [`measuring failed: ${asText(error)}`],
			};
		}
		window.parent.postMessage({ toolRender: true, report }, '*');
	}

	const settle = () => setTimeout(send, SETTLE_MS);
	if (document.readyState === 'complete') settle();
	else window.addEventListener('load', settle, { once: true });
	setTimeout(send, GIVE_UP_MS);
})();
