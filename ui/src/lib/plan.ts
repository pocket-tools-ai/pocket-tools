// The phone's store sells the plan. The agent gateway is handed the purchase,
// and takes what the models cost from its credits.
import {
	type Purchase,
	PurchaseState,
	acknowledgePurchase,
	getProducts,
	purchase,
	restorePurchases,
} from '@choochmeque/tauri-plugin-iap-api';

import { handOverPlan } from './gateway';

/** The same id in both stores. */
const PLAN = 'plan_monthly';

// An alias, not an interface: only an alias can be checked against plain JSON.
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

/** Also for a purchase that never reached the gateway before. Resolves with
 * whether the gateway took it. */
export async function handOverPlanFromStore(): Promise<boolean> {
	let plan: BoughtPlan | undefined;
	try {
		const { purchases } = await restorePurchases('subs');
		plan = purchases.map(planIn).find(plan => plan);
	} catch {
		// No store to ask: a computer.
	}
	if (!plan) return false;
	return handOverPlan(plan).then(
		() => true,
		() => false,
	);
}

/** Undefined where there is no store to buy it in. */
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

export async function buyPlan(): Promise<void> {
	const bought = await purchase(PLAN, 'subs');
	const plan = planIn(bought);
	if (!plan) throw new Error('The store has not let the purchase through');
	// Google Play gives back what nobody acknowledged within three days.
	if (!bought.isAcknowledged) await acknowledgePurchase(bought.purchaseToken);
	await handOverPlan(plan);
}
