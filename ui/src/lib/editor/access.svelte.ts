// Whether the tool editor's models can be used: the agent gateway refuses a
// call when nobody is signed in or no plan pays, and what is missing is
// then offered.
import { type Refused, creditsQuery, signOut } from '../gateway';
import { findPlan } from '../plan';
import { queryClient } from '../queries/client';

export type Missing = 'sign-in' | 'plan';

/** What a refusal comes to: what is missing is offered, and `granted` says
 * whether it is there once the person answered; or the plan is there, and
 * the credits it gave are used up until it gives more, when it `renews` if
 * that is known. */
export type Refusal =
	{ granted: Promise<boolean> } | { usedUp: { renews: Date | undefined } };

export class Access {
	offering = $state<Missing>();
	private planHandedOver = false;
	private answerOffer?: (granted: boolean) => void;
	private offerAnswered?: Promise<boolean>;

	/** The plan the phone's store has for whoever is signed in is handed
	 * over. */
	async resume() {
		this.planHandedOver = await findPlan();
	}

	async refuse(refused: Refused): Promise<Refusal> {
		if (refused === 'unpaid') return this.unpaid();
		signOut().catch(error => console.error('Could not sign out', error));
		return this.offer('sign-in');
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
			.query(creditsQuery())
			.catch(() => undefined);
		const renews = credits?.renews ? new Date(credits.renews) : undefined;
		return { usedUp: { renews } };
	}

	private offer(missing: Missing): Refusal {
		this.offering = missing;
		this.offerAnswered ??= new Promise(answer => (this.answerOffer = answer));
		return { granted: this.offerAnswered };
	}

	/** The person answered the offer: `granted` if it is no longer missing. */
	async offered(granted: boolean) {
		const answer = this.answerOffer;
		this.offering = undefined;
		this.answerOffer = this.offerAnswered = undefined;
		// A plan bought before signing in, or under whoever signed in now, is
		// handed over for them.
		if (granted) this.planHandedOver = await findPlan();
		answer?.(granted);
	}
}
