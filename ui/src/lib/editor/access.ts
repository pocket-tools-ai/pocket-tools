// Whether the tool editor's models can be used: the agent gateway refuses a
// call when nobody is signed in or no plan pays, and what is missing is
// then offered.
import { signal } from 'signalium';

import { forgetSession, resumeSession } from '../account';
import { findPlan } from '../plan';

export type Missing = 'sign-in' | 'plan';

/** What a refusal comes to: what is missing is offered, and `granted` says
 * whether it is there once the person answered; or the plan is there, and
 * its week's credits are used up. */
export type Refusal = { granted: Promise<boolean> } | 'credits-used-up';

export class Access {
	offering = signal<Missing | undefined>(undefined);
	private storeHasPlan = false;
	private answerOffer?: (granted: boolean) => void;
	private offerAnswered?: Promise<boolean>;

	/** Who was signed in is again, and the plan the phone's store has for
	 * them is handed over. */
	async resume() {
		await resumeSession();
		this.storeHasPlan = await findPlan();
	}

	/** Nothing if `why` is not the gateway refusing. */
	refuse(why: string): Refusal | undefined {
		if (why === 'signed-out') {
			forgetSession();
			return this.offer('sign-in');
		}
		if (why === 'unpaid')
			return this.storeHasPlan ? 'credits-used-up' : this.offer('plan');
		return undefined;
	}

	private offer(missing: Missing): Refusal {
		this.offering.value = missing;
		this.offerAnswered ??= new Promise(answer => (this.answerOffer = answer));
		return { granted: this.offerAnswered };
	}

	/** The person answered the offer: `granted` if it is no longer missing. */
	async offered(granted: boolean) {
		const was = this.offering.value;
		const answer = this.answerOffer;
		this.offering.value = undefined;
		this.answerOffer = this.offerAnswered = undefined;
		// A plan bought before signing in is handed over now.
		if (granted) this.storeHasPlan = was === 'plan' || (await findPlan());
		answer?.(granted);
	}
}
