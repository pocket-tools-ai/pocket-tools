import {
	chmodSync,
	existsSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before } from 'node:test';

/** An `xdg-open` of this test's stands for the system's browser: the apps it
 * launches inherit its environment. Answers what it was given to open. */
export function simulateBrowserOfTheSystem(): () => string[] {
	let dir: string;
	const pathBefore = process.env.PATH;
	const openedFile = () => path.join(dir, 'opened');
	before(() => {
		dir = mkdtempSync(path.join(tmpdir(), 'eines-e2e-browser-'));
		const program = path.join(dir, 'xdg-open');
		writeFileSync(
			program,
			`#!/bin/sh\nprintf '%s\\n' "$1" >> '${openedFile()}'\n`,
		);
		chmodSync(program, 0o755);
		process.env.PATH = `${dir}:${pathBefore}`;
	});
	after(() => {
		process.env.PATH = pathBefore;
		rmSync(dir, { recursive: true, force: true });
	});
	return () =>
		existsSync(openedFile())
			? readFileSync(openedFile(), 'utf8').trim().split('\n')
			: [];
}
