import { emptyScreen } from './lib/screens.js';

/** For a link to a recipe that is not there any more. */
export const goneScreen = $h =>
	emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Aquesta recepta no hi és: l’han esborrat o encara no ha arribat.' });
