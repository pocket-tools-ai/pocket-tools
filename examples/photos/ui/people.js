import { mutate } from './__api.js';
import { offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';

/** Call it each time the tool opens. Only who has said who they are is offered to others. */
export async function letOthersAddMe() {
	await refreshMyProfile();
	if (await offerToIntroduceMyself()) await mutate('let-others-add-me').catch(console.warn);
}
