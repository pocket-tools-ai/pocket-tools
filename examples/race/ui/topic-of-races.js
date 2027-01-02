import { get, query } from './__api.js';

/** Where those who wait to race, and those who do, tell each other what is not kept. */
export const topicOfRaces = await get(query('topic-of-races'));
