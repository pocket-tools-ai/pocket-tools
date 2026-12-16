// What the interface asks of the app, by area as the app's commands are.
import { data } from './backend/data';
import { editor } from './backend/editor';
import { gateway } from './backend/gateway';
import { personal } from './backend/personal';
import { tools } from './backend/tools';

export type { Tool } from './backend/personal';

export const backend = { personal, tools, data, editor, gateway };

export async function startBackend() {
	await personal.watchTools();
	tools.watchChangeRequests();
}
