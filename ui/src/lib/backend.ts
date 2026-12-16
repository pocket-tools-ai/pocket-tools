// What the interface asks of the app, by area as the app's commands are.
// What it reads of the app's data, it reads through `queries`.
import { data } from './backend/data';
import { editor } from './backend/editor';
import { gateway } from './backend/gateway';
import { tools } from './backend/tools';

export const backend = { tools, data, editor, gateway };
