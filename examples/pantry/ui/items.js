import { query } from './__api.js';
import { follow } from './lib/queries.js';

export const itemsOf = context => follow(context, 'items');

export const byName = (a, b) => a.name.localeCompare(b.name, 'ca');

// For what goes on after the screen it began in has closed.
let latestItems = [];
query('items').subscribe(items => (latestItems = items));

/** `undefined` if someone removed it. */
export const latestItem = hash => latestItems.find(item => item.hash === hash);
