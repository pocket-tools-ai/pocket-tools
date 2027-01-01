import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const TOOL_API = readFileSync(
	new URL('../../toolkit/api.js', import.meta.url),
	'utf8',
);

interface ToolTexts {
	language: string | null;
	name: string;
	messages: Record<string, string | Record<string, string>>;
}

interface ToolApi {
	language?: string;
	translate: (key: string, values?: object) => string;
}

let loadedCount = 0;

/** The tool API as a page has it once `__texts.js` ran. */
async function toolApi(toolTexts?: ToolTexts): Promise<ToolApi> {
	Object.assign(globalThis, {
		window: {
			toolTexts,
			addEventListener: () => {},
			location: { search: '' },
			navigator: {},
		},
	});
	// Another address each time, or it would be the same module.
	const source = `${TOOL_API}\n// ${++loadedCount}`;
	return import(`data:text/javascript,${encodeURIComponent(source)}`);
}

const songbook = (language: string, songs: object | string) =>
	toolApi({
		language,
		name: 'Cançoner',
		messages: { songs, added_by: 'Afegida per {name}, {when}' } as never,
	});

test('a message is said with the values it is given', async () => {
	const { translate, language } = await songbook('ca', 'cançons');
	assert.equal(language, 'ca');
	const said = translate('added_by', { name: '{when} $&' });
	assert.equal(said, 'Afegida per {when} $&, {when}');
});

test('a plural goes by its count and the language', async () => {
	const catalan = await songbook('ca', {
		one: '{count} cançó',
		other: '{count} cançons',
	});
	assert.equal(catalan.translate('songs', { count: 1 }), '1 cançó');
	assert.equal(catalan.translate('songs', { count: 0 }), '0 cançons');
	const polish = await songbook('pl', { few: 'kilka', other: 'inne' });
	assert.equal(polish.translate('songs', { count: 3 }), 'kilka');
	assert.equal(polish.translate('songs', { count: 5 }), 'inne');
	assert.throws(() => polish.translate('songs'), /count/);
});

test('a message there is not is a mistake to fix', async () => {
	const { translate } = await songbook('ca', 'cançons');
	assert.throws(() => translate('sing'), /no message sing/);
	assert.throws(() => translate('toString'), /no message toString/);
});

test('a tool that can not be translated has the language of the device', async () => {
	const untranslated = { language: null, name: 'Compra', messages: {} };
	assert.equal((await toolApi(untranslated)).language, undefined);
	assert.equal((await toolApi()).language, undefined);
});
