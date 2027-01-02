import { type App, UI_TIMEOUT } from './app.ts';

export async function openToolMenu(app: App) {
	await openMenuOf(app, await app.$('tool-tile').getElement());
}

async function openMenuOf(app: App, tile: WebdriverIO.Element) {
	// The WebDriver server's right click sends no contextmenu event.
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
}

type ToolAction =
	'merge' | 'invite' | 'edit' | 'clone' | 'authors' | 'permissions' | 'delete';

// The WebDriver server clicks the element itself, so it has to be the link.
export const toolMenuItem = (app: App, action: ToolAction) =>
	app.browser.$(`[data-testid="tool-menu-${action}"] .item-link`);

export async function toolAction(app: App, action: ToolAction) {
	await openToolMenu(app);
	await toolMenuItem(app, action).click();
}

export async function openPermissionsPage(app: App, name: string) {
	for await (const tile of app.browser.$$('[data-testid="tool-tile"]')) {
		if (!(await tile.getText()).includes(name)) continue;
		await openMenuOf(app, tile);
		return toolMenuItem(app, 'permissions').click();
	}
	throw new Error(`there is no tool called ${name}`);
}

/** The app keeps no browser history, so the driver's own back goes nowhere. */
export async function goBack(app: App) {
	await app.browser.$('.page-current .navbar .back').click();
}

/** What a person goes through the first time, up to the launcher. */
export async function fillInIdentity(app: App, name: string) {
	await app.untilPage('welcome-page');
	const start = app.$('welcome-start');
	await app.browser.waitUntil(async () => {
		if (await start.isExisting()) return true;
		// A screen still coming in is not gone on from yet.
		await app.$('welcome-next').click();
		await app.browser.pause(500);
		return false;
	});
	await start.click();
	await app.untilPage('identity-page');
	await app.browser.$('.page-current input[name="name"]').setValue(name);
	await app.$('identity-save').click();
	await app.untilPage('launcher-page');
	// What is explained the first time has a spec of its own.
	await app.browser.execute(() =>
		window.appForTests.markAllFirstStepsExplained(),
	);
}

export function dialog(app: App) {
	return app.browser.$('.dialog.modal-in');
}

const LAUNCHER_WINDOW = 'main';

export async function toolWindow(app: App) {
	const windows = await app.browser.getWindowHandles();
	return windows.find(window => window.startsWith('tool-'));
}

export async function untilToolShown(app: App, timeout = UI_TIMEOUT) {
	await app.browser.waitUntil(
		async () => (await toolWindow(app)) !== undefined,
		{ timeout, timeoutMsg: 'the tool never got its window' },
	);
	await inToolWindow(app, () =>
		app.$('tool-frame').waitForDisplayed({ timeout }),
	);
}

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

/** For what a tool may do only as the person taps. */
export async function tapInToolAsAPerson(
	app: App,
	toolName: string,
	selector: string,
) {
	const boxOf = (selector: string) =>
		app.browser.execute(selector => {
			const { x, y, width, height } = document
				.querySelector(selector)!
				.getBoundingClientRect();
			return { x, y, width, height };
		}, selector);
	const frame = await inToolWindow(app, () =>
		boxOf('[data-testid="tool-frame"]'),
	);
	const target = await inToolFrame(app, () => boxOf(selector));
	await app.tapInWindow(
		toolName,
		frame.x + target.x + target.width / 2,
		frame.y + target.y + target.height / 2,
	);
}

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

/** Someone's tool is offered only once it came through the relay. */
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

/** With nothing on the page to paste into. */
export async function paste(app: App, text: string) {
	await app.browser.execute(text => {
		const clipboardData = new DataTransfer();
		clipboardData.setData('text/plain', text);
		document.dispatchEvent(new ClipboardEvent('paste', { clipboardData }));
	}, text);
}

export async function webLink(app: App): Promise<string> {
	return app.browser.execute(() => window.appForTests.shareLink());
}

export async function sharedLink(app: App): Promise<string> {
	return asAppLink(await webLink(app));
}

/** A desktop takes the app's own kind of link, not the web's. */
export function asAppLink(webLink: string): string {
	const link = new URL(webLink);
	const code = link.pathname.split('/')[1];
	const route = link.hash.slice(1);
	const at = route ? `&route=${encodeURIComponent(route)}` : '';
	return `einesdebutxaca://install?invite=${code}${at}`;
}

export async function showInvite(app: App): Promise<string> {
	await toolAction(app, 'invite');
	await app.untilPage('invite-page');
	return shownInviteLink(app);
}

export async function shownInviteLink(app: App): Promise<string> {
	const link = app.$('copyable-text');
	await link.waitForDisplayed();
	return link.getText();
}

/** The page of the app's only tool, as what it runs has it. */
export async function toolText(app: App): Promise<string> {
	// Opening it moves it to the newest version that arrived.
	await openTool(app);
	await leaveTool(app);
	return app.browser.execute(() => window.appForTests.toolFile('index.html'));
}
