// Whether the tool editor's models can be used: the agent gateway refuses a
// call when nobody is signed in or no plan pays, and what is missing is
// then offered.
import { signal } from 'signalium';

import { forgetSession, resumeSession } from '../account';
import { findPlan } from '../plan';
import { queryClient } from '../queries/client';
import { gatewayQueries } from '../queries/gateway';

export type Missing = 'sign-in' | 'plan';

/** What a refusal comes to: what is missing is offered, and `granted` says
 * whether it is there once the person answered; or the plan is there, and
 * the credits it gave are used up until it gives more, when it `renews` if
 * that is known. */
export type Refusal =
	{ granted: Promise<boolean> } | { usedUp: { renews: Date | undefined } };

export class Access {
	offering = signal<Missing | undefined>(undefined);
	private planHandedOver = false;
	private answerOffer?: (granted: boolean) => void;
	private offerAnswered?: Promise<boolean>;

	/** Who was signed in is again, and the plan the phone's store has for
	 * them is handed over. */
	async resume() {
		await resumeSession();
		this.planHandedOver = await findPlan();
	}

	/** Nothing if `why` is not the gateway refusing. */
	refuse(why: string): Promise<Refusal> | undefined {
		if (why === 'signed-out') {
			forgetSession().catch(error =>
				console.error('Could not forget the session', error),
			);
			return Promise.resolve(this.offer('sign-in'));
		}
		if (why === 'unpaid') return this.unpaid();
		return undefined;
	}

	// The store's plan may never have reached the gateway: it is handed over
	// again before anyone is told their credits are used up.
	private async unpaid(): Promise<Refusal> {
		const handedOverBefore = this.planHandedOver;
		this.planHandedOver = await findPlan();
		if (!this.planHandedOver) return this.offer('plan');
		// It reached the gateway only now: nothing is missing any more.
		if (!handedOverBefore) return { granted: Promise.resolve(true) };
		const credits = await queryClient
			.query(gatewayQueries.credits())
			.catch(() => undefined);
		const renews = credits?.renews ? new Date(credits.renews) : undefined;
		return { usedUp: { renews } };
	}

	private offer(missing: Missing): Refusal {
		this.offering.value = missing;
		this.offerAnswered ??= new Promise(answer => (this.answerOffer = answer));
		return { granted: this.offerAnswered };
	}

	/** The person answered the offer: `granted` if it is no longer missing. */
	async offered(granted: boolean) {
		const answer = this.answerOffer;
		this.offering.value = undefined;
		this.answerOffer = this.offerAnswered = undefined;
		// A plan bought before signing in, or under whoever signed in now, is
		// handed over for them.
		if (granted) this.planHandedOver = await findPlan();
		answer?.(granted);
	}
}
