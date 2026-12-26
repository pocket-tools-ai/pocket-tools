import type { ToolApiForTests } from '../../ui/src/lib/e2e.ts';
import type { App } from './app.ts';

export const simulateVoice = (
	app: App,
	voice: Parameters<ToolApiForTests['simulateVoice']>[0],
) =>
	app.browser.execute(voice => window.appForTests.simulateVoice(voice), voice);

// Framework7's own text box, which takes an id and no test id.
export const typedBox = (app: App) => app.browser.$('#editor-typed');

export async function endTalk(app: App) {
	await app.$('editor-end-talk').click();
	await typedBox(app).waitForDisplayed();
}
