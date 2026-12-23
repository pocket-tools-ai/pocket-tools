import type { ToolApiForTests } from '../../ui/src/lib/e2e.ts';
import type { App } from './app.ts';
import { dialog } from './gestures.ts';

/** The voice the next talk in the editor has, as `toolApiForTests` says. */
export const standInVoice = (
	app: App,
	voice: Parameters<ToolApiForTests['standInVoice']>[0],
) =>
	app.browser.execute(
		voice => window.toolApiForTests.standInVoice(voice),
		voice,
	);

// Framework7's own text box, which takes an id and no test id.
export const typedBox = (app: App) => app.browser.$('#editor-typed');

/** Ends the editor's talk, for the text box. */
export async function endTalk(app: App) {
	await app.$('editor-end-talk').click();
	await typedBox(app).waitForDisplayed();
}

/** Opens the editor by `opening` it, which starts a live talk, and ends
 * the talk to type. */
export async function openEditorAtHome(app: App, opening: () => Promise<void>) {
	await standInVoice(app, { said: 'Hola! Què hi vols canviar?' });
	await opening();
	await app.page('tool-editor-page');
	await endTalk(app);
}

/** Until the editor waits on nothing: a change request opens with the
 * coding agent introducing it, and the buttons that end editing wait
 * for that. */
export async function untilIdle(app: App) {
	await app.browser.waitUntil(
		() =>
			app.browser.execute(
				() =>
					!document.querySelector(
						'.page-current [data-testid="editor-working"]',
					) &&
					!document.querySelector(
						'.page-current [data-testid^="editor-"][aria-disabled="true"]',
					),
			),
		{ timeoutMsg: 'the editor never stopped working' },
	);
}

/** Taps the bottom right button that ends editing, and answers what it asks
 * with the button that says `answer`, or else with yes. */
export async function finishEditing(app: App, testId: string, answer?: string) {
	await app.$(testId).click();
	const buttons = dialog(app).$$('.dialog-button');
	if (!answer) return buttons[1].click();
	await dialog(app).waitForDisplayed();
	for (const button of await buttons.getElements())
		if ((await button.getText()).trim().toLowerCase() === answer.toLowerCase())
			return button.click();
	throw new Error(`nothing in the dialog says ${answer}`);
}

/** Types a change and waits for the editor to answer it, and to be done
 * with it. */
export async function ask(app: App, change: string, answer: string) {
	await typedBox(app).setValue(change);
	await app.$('editor-send').click();
	await app.browser.waitUntil(
		async () => (await app.$('editor-conversation').getText()).includes(answer),
		{ timeoutMsg: `the editor never answered ${answer}` },
	);
	// The answer shows while what it changed is still being checked.
	await untilIdle(app);
}
