import { manifest } from './__api.js';
import { Board, NewCard, NewColumn } from './board-page.js';
import { Card } from './card-page.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
import { refreshMyProfile } from './lib/profiles.js';
import { startApp, theme } from './lib/screens.js';

const { name } = await manifest();
document.title = name;

const overTheBoard = component => ({ [theme === 'md' ? 'sheet' : 'popup']: { component } });

startApp({
	colors: { primary: '#1864ab' },
	routes: [
		{ path: '/', component: (props, context) => Board({ name }, context) },
		{ path: '/card/new/:column/', ...overTheBoard(NewCard) },
		{ path: '/column/new/', ...overTheBoard(NewColumn) },
		{ path: '/card/:card/', component: Card },
	],
});

bringInFromTheOriginal();
refreshMyProfile();
