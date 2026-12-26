import { type App, UI_TIMEOUT } from './app.ts';

export async function openToolMenu(app: App) {
	await openMenuOf(app, await app.$('tool-tile').getElement());
}

async function openMenuOf(app: App, tile: WebdriverIO.Element) {
	// The WebDriver server's right click sends no contextmenu event, which is
	// what a right click opens the menu with.
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
}

type ToolAction = 'delete' | 'share' | 'edit' | 'manage';

// The WebDriver server clicks the element itself, and a menu item is tapped
// on its link.
export const toolMenuItem = (app: App, action: ToolAction) =>
	app.browser.$(`[data-testid="tool-menu-${action}"] .item-link`);

/** What a right click on the tool offers, in a menu over its tile. */
export async function toolAction(app: App, action: ToolAction) {
	await openToolMenu(app);
	await toolMenuItem(app, action).click();
}

/** Opens the manage page of the tool of that name, of several. */
export async function openManagePage(app: App, name: string) {
	for await (const tile of app.browser.$$('[data-testid="tool-tile"]')) {
		if (!(await tile.getText()).includes(name)) continue;
		await openMenuOf(app, tile);
		return toolMenuItem(app, 'manage').click();
	}
	throw new Error(`there is no tool called ${name}`);
}

/** Taps the arrow at the top of the page, as a person does: the app keeps
 * no browser history, so the driver's own back goes nowhere. */
export async function goBack(app: App) {
	await app.browser.$('.page-current .navbar .back').click();
}

/** The first time the app starts it asks the person who they are, before
 * anything else. */
export async function fillInIdentity(app: App, name: string) {
	await app.untilPage('identity-page');
	await app.browser.$('.page-current input[name="name"]').setValue(name);
	await app.$('identity-save').click();
	await app.untilPage('launcher-page');
}

export function dialog(app: App) {
	return app.browser.$('.dialog.modal-in');
}

const LAUNCHER_WINDOW = 'main';

export async function toolWindow(app: App) {
	const windows = await app.browser.getWindowHandles();
	return windows.find(window => window.startsWith('tool-'));
}

/** Waits for the tool to show in its own window, as on a desktop, and goes
 * back to driving the launcher's. */
export async function untilToolShown(app: App, timeout = UI_TIMEOUT) {
	await app.browser.waitUntil(
		async () => (await toolWindow(app)) !== undefined,
		{ timeout, timeoutMsg: 'the tool never got its window' },
	);
	await inToolWindow(app, () =>
		app.$('tool-frame').waitForDisplayed({ timeout }),
	);
}

/** As a person closes the tool's window. */
export async function leaveTool(app: App) {
	await app.browser.switchToWindow((await toolWindow(app))!);
	await app.browser.closeWindow();
	await app.browser.switchToWindow(LAUNCHER_WINDOW);
	await app.browser.waitUntil(
		async () => (await toolWindow(app)) === undefined,
		{ timeoutMsg: "the tool's window never closed" },
	);
}

export async function openTool(app: App) {
	await app.$('tool-tile').click();
	await untilToolShown(app);
}

/** Does `use` in the tool's window, over the tool, and goes back to driving
 * the launcher's. */
export async function inToolWindow<T>(
	app: App,
	use: () => Promise<T>,
): Promise<T> {
	await app.browser.switchToWindow((await toolWindow(app))!);
	try {
		return await use();
	} finally {
		await app.browser.switchToWindow(LAUNCHER_WINDOW);
	}
}

/** Does `use` inside the tool itself, as a person touching its screen, and
 * goes back to driving the launcher's window. */
export async function inToolFrame<T>(
	app: App,
	use: () => Promise<T>,
): Promise<T> {
	return inToolWindow(app, async () => {
		await app.browser.switchFrame(app.$('tool-frame'));
		try {
			return await use();
		} finally {
			await app.browser.switchFrame(null);
		}
	});
}

/** Answers what the app asks over the tool, with the button of that test
 * id. */
export async function answerInToolWindow(app: App, button: string) {
	await inToolWindow(app, async () => {
		await app.$(button).waitForClickable();
		await app.$(button).click();
		await app.browser.$('.dialog.modal-in').waitForExist({ reverse: true });
	});
}

export async function untilToolText(
	app: App,
	selector: string,
	isExpected: (text: string) => boolean,
	timeoutMsg: string,
) {
	await inToolFrame(app, () =>
		app.browser.waitUntil(
			async () => isExpected(await app.browser.$(selector).getText()),
			{ timeout: 20_000, timeoutMsg },
		),
	);
}

/** As a person opens a tool file while the app runs. */
export async function openToolFile(app: App, file: string) {
	await app.browser.execute(
		opened => void window.appForTests.openToolFile(opened),
		file,
	);
}

export async function installToolFile(app: App, file: string) {
	await openToolFile(app, file);
	await agreeToInstall(app);
	await untilToolShown(app, 30_000);
}

/** Says yes when the app asks whether to install a shared tool. Someone's
 * tool is only offered once its author's versions arrived, through the
 * relay. */
export async function agreeToInstall(app: App, timeout = UI_TIMEOUT) {
	// The checking dialog may still be fading out.
	const buttons = () =>
		app.browser.$$('.install-dialog.modal-in:not(.modal-out) .dialog-button');
	await app.browser.waitUntil(async () => (await buttons().length) === 2, {
		timeout,
		timeoutMsg: 'the app never asked whether to install the tool',
	});
	await buttons()[1].click();
}

/** The web link the person gets when they share the tool: it opens where
 * they last were in it. */
export async function webLink(app: App): Promise<string> {
	return app.browser.execute(() => window.appForTests.shareLink());
}

/** The link to the app's tool, as a desktop app gets it: on a phone the web
 * link opens the app where it is installed; a desktop gets the app's own
 * kind of link. */
export async function sharedLink(app: App): Promise<string> {
	const link = new URL(await webLink(app));
	const hash = link.pathname.split('/')[1];
	const route = link.hash.slice(1);
	const at = route ? `&route=${encodeURIComponent(route)}` : '';
	return `einesdebutxaca://install?tool=${hash}${at}`;
}
