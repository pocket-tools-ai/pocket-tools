import type { AppForTests } from '../../ui/src/lib/e2e.ts';
import type { App } from './app.ts';
import { dialog } from './gestures.ts';

export const simulateVoice = (
	app: App,
	voice: Parameters<AppForTests['simulateVoice']>[0],
) =>
	app.browser.execute(voice => window.appForTests.simulateVoice(voice), voice);

// Framework7's own text box, which takes an id and no test id.
export const typedBox = (app: App) => app.browser.$('#editor-typed');

export async function endTalk(app: App) {
	await app.$('editor-end-talk').click();
	await typedBox(app).waitForDisplayed();
}

/** Opens the editor by `opening` it, which starts a live talk, and ends the
 * talk to type. */
export async function openEditorAtHome(app: App, opening: () => Promise<void>) {
	await simulateVoice(app, { said: 'Hola! Què hi vols canviar?' });
	await opening();
	await app.untilPage('tool-editor-page');
	await endTalk(app);
}

/** The buttons that end editing wait for the coding agent. */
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

/** Answers what the button asks with the dialog's button that says `answer`,
 * or else with its second. */
export async function finishEditing(app: App, testId: string, answer?: string) {
	await app.$(testId).click();
	await dialog(app).waitForDisplayed();
	const buttons = dialog(app).$$('.dialog-button');
	if (!answer) return buttons[1].click();
	for (const button of await buttons.getElements())
		if ((await button.getText()).trim().toLowerCase() === answer.toLowerCase())
			return button.click();
	throw new Error(`nothing in the dialog says ${answer}`);
}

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

/** In a talk: nothing else renames a tool in the editor. */
export async function renameInEditor(app: App, name: string) {
	await simulateVoice(app, { named: name });
	await app.$('editor-talk').click();
	await app.browser.waitUntil(
		async () =>
			(await app.browser.execute(() => window.appForTests.lastNamed())) ===
			name,
		{ timeoutMsg: `the tool was never called ${name}` },
	);
	await endTalk(app);
}
