// Whether the tool editor's models can be used: the agent gateway refuses a
// call when nobody is signed in or no plan pays, and what is missing is
// then offered.
import { type GatewayRefusalReason, creditsQuery, signOut } from '../gateway';
import { handOverPlanFromStore } from '../plan';
import { queryClient } from '../queries/client';

export type MissingAccess = 'sign-in' | 'plan';

/** What a refusal comes to: what is missing is offered, and `granted` says
 * whether it is there once the person answered; or the plan is there, and
 * the credits it gave are used up until it gives more, when it `renews` if
 * that is known. */
export type Refusal =
	{ granted: Promise<boolean> } | { usedUp: { renews: Date | undefined } };

export class GatewayAccess {
	offering = $state<MissingAccess>();
	private planHandedOver = false;
	private answerOffer?: (granted: boolean) => void;
	private offerAnswered?: Promise<boolean>;

	async handOverPlanFromStore() {
		this.planHandedOver = await handOverPlanFromStore();
	}

	async offerMissingAccess(refused: GatewayRefusalReason): Promise<Refusal> {
		if (refused === 'unpaid') return this.offerPlanUnlessPaid();
		signOut().catch(error => console.error('Could not sign out', error));
		return this.offer('sign-in');
	}

	// The store's plan may never have reached the gateway: it is handed over
	// again before anyone is told their credits are used up.
	private async offerPlanUnlessPaid(): Promise<Refusal> {
		const handedOverBefore = this.planHandedOver;
		this.planHandedOver = await handOverPlanFromStore();
		if (!this.planHandedOver) return this.offer('plan');
		// It reached the gateway only now: nothing is missing any more.
		if (!handedOverBefore) return { granted: Promise.resolve(true) };
		const credits = await queryClient
			.query(creditsQuery())
			.catch(() => undefined);
		const renews = credits?.renews ? new Date(credits.renews) : undefined;
		return { usedUp: { renews } };
	}

	private offer(missing: MissingAccess): Refusal {
		this.offering = missing;
		this.offerAnswered ??= new Promise(answer => (this.answerOffer = answer));
		return { granted: this.offerAnswered };
	}

	/** The person answered the offer: `granted` if it is no longer missing. */
	async closeOffer(granted: boolean) {
		const answer = this.answerOffer;
		this.offering = undefined;
		this.answerOffer = this.offerAnswered = undefined;
		// A plan bought before signing in, or under whoever signed in now, is
		// handed over for them.
		if (granted) this.planHandedOver = await handOverPlanFromStore();
		answer?.(granted);
	}
}
