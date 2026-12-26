import { type GatewayRefusalReason, creditsQuery, signOut } from '../gateway';
import { handOverPlanFromStore } from '../plan';
import { queryClient } from '../queries/client';

export type MissingAccess = 'sign-in' | 'plan';

/** `granted` resolves once the person answered the offer. `usedUp`: they have
 * the plan, but its credits are spent until it `renews`, if that is known. */
export type Refusal =
	{ granted: Promise<boolean> } | { usedUp: { renews: Date | undefined } };

export class GatewayAccess {
	offering = $state<MissingAccess>();
	private planHandedOver = false;
	private answerOffer?: (granted: boolean) => void;
	private offerAnswered?: Promise<boolean>;

	async handOverPlanFromStore() {
		this.planHandedOver = await handOverPlanFromStore().catch(error => {
			console.info('No plan was handed over', error);
			return false;
		});
	}

	async offerMissingAccess(refused: GatewayRefusalReason): Promise<Refusal> {
		if (refused === 'unpaid') return this.offerPlanUnlessPaid();
		signOut().catch(error => console.error('Could not sign out', error));
		return this.offer('sign-in');
	}

	// The store's plan may never have reached the gateway.
	private async offerPlanUnlessPaid(): Promise<Refusal> {
		const handedOverBefore = this.planHandedOver;
		await this.handOverPlanFromStore();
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

	async closeOffer(granted: boolean) {
		const answer = this.answerOffer;
		this.offering = undefined;
		this.answerOffer = this.offerAnswered = undefined;
		// A plan bought before signing in is handed over for whoever signed in.
		if (granted) await this.handOverPlanFromStore();
		answer?.(granted);
	}
}
