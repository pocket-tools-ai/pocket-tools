import { manifest, mutate, readOnly } from './__api.js';
import { BoardPage } from './board-page.js';
import { titleOf } from './boards.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
import { refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, firstNavbarClass, sayItWasNotSaved, startApp } from './lib/screens.js';
import { boundsOf, linesOf } from './strokes.js';

const { name } = await manifest();
document.title = name;

// A dot alone would fill the card.
const SMALLEST_SEEN = 1500;

function preview($h, strokes) {
	const { left, top, width, height } = boundsOf(strokes) ?? { left: 0, top: 0, width: 0, height: 0 };
	const [wide, tall] = [width, height].map(length => Math.max(length, SMALLEST_SEEN));
	const seen = [left - (wide - width) / 2, top - (tall - height) / 2, wide, tall];
	const lines = strokes.flatMap(stroke => linesOf(stroke).map(line => ({ ...line, color: stroke.color })));
	return $h`
		<svg class="preview" viewBox=${seen.join(' ')} aria-hidden="true">
			${lines.map(({ path, width, color }) => $h`<path d=${path} stroke-width=${width} style=${{ stroke: `var(--${color})` }}></path>`)}
		</svg>`;
}

async function Boards(props, context) {
	const { $h, $f7router, $theme } = context;
	const allBoards = await follow(context, 'all-boards');

	// It opens at once: what people come for is to draw, and it can be named later.
	let isAdding = false;
	const add = async () => {
		if (isAdding) return;
		isAdding = true;
		try {
			$f7router.navigate(`/board/${await mutate('add-board')}/`);
		} catch (error) {
			sayItWasNotSaved(error);
		}
		isAdding = false;
	};

	const card = board => $h`
		<a href=${`/board/${board.hash}/`} class="card no-margin open-board" key=${board.hash}>
			<div class="card-content card-content-padding">
				${preview($h, board.strokes)}
				<div class="margin-top">${titleOf(board)}</div>
			</div>
		</a>`;

	return () => {
		const boards = allBoards.value.toReversed();
		return $h`
		<div class="page" data-name="boards">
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
				${boards.length > 0
					? $h`<div class="block"><div class="grid grid-cols-2 grid-gap" id="boards">${boards.map(card)}</div></div>`
					: emptyScreen($h, { id: 'empty', iosIcon: 'scribble', mdIcon: 'gesture', text: readOnly ? 'No hi ha cap pissarra.' : 'No hi ha cap pissarra. Toca + per fer la primera.' })}
			</div>
		</div>`;
	};
}

startApp({
	colors: { primary: '#1971c2' },
	routes: [
		{ path: '/', component: Boards },
		{ path: '/board/:board/', component: BoardPage },
	],
});

bringInFromTheOriginal();
refreshMyProfile();
