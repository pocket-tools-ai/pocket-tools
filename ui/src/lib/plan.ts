// The plan that pays for the tool editor's models: a subscription in the
// phone's store, for whoever is signed in. The store sells it; the agent
// gateway is handed the purchase, and from then on takes what the models
// cost from the plan's credits.
import {
	type Purchase,
	PurchaseState,
	acknowledgePurchase,
	getProducts,
	purchase,
	restorePurchases,
} from '@choochmeque/tauri-plugin-iap-api';

import { backend } from './backend';

/** The plan's product, under the same id in both stores. */
const PLAN = 'plan_monthly';

/** A plan as its store sold it, for the agent gateway to pass on. */
// An alias, not an interface: the app takes it as plain JSON, which only an
// alias's shape can be checked against.
export type BoughtPlan = {
	platform: 'ios' | 'android';
	/** The App Store's signed transaction, or Google Play's purchase token. */
	token: string;
	product: string;
};

function planIn(bought: Purchase): BoughtPlan | undefined {
	if (bought.productId !== PLAN) return undefined;
	if (bought.purchaseState !== PurchaseState.PURCHASED) return undefined;
	const product = bought.productId;
	return bought.jwsRepresentation
		? { platform: 'ios', token: bought.jwsRepresentation, product }
		: { platform: 'android', token: bought.purchaseToken, product };
}

/** Looks for the plan in the phone's store, and hands it over for whoever
 * is signed in: a purchase that never reached the agent gateway does so
 * the next time. Resolves with whether the gateway took one. */
export async function findPlan(): Promise<boolean> {
	let plan: BoughtPlan | undefined;
	try {
		const { purchases } = await restorePurchases('subs');
		plan = purchases.map(planIn).find(plan => plan);
	} catch {
		// No store to ask: a computer.
	}
	if (!plan) return false;
	return backend.gateway.handOverPlan(plan).then(
		() => true,
		() => false,
	);
}

/** What the plan costs here, as the store says it. Nothing where there is
 * no store to buy it in. */
export async function planPrice(): Promise<string | undefined> {
	try {
		const { products } = await getProducts([PLAN], 'subs');
		const plan = products[0];
		// Google Play prices each phase of an offer: the last is what it
		// costs from then on.
		const phases = plan?.subscriptionOfferDetails?.[0]?.pricingPhases;
		return plan?.formattedPrice ?? phases?.at(-1)?.formattedPrice;
	} catch {
		return undefined;
	}
}

/** Buys the plan, in the store's own sheet, for whoever is signed in.
 * Rejects if it was not bought. */
export async function buyPlan(): Promise<void> {
	const bought = await purchase(PLAN, 'subs');
	const plan = planIn(bought);
	if (!plan) throw new Error('The store has not let the purchase through');
	// Google Play gives back what nobody acknowledged within three days.
	if (!bought.isAcknowledged) await acknowledgePurchase(bought.purchaseToken);
	await backend.gateway.handOverPlan(plan);
}
