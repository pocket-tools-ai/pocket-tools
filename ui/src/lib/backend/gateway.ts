import { commands } from '../bindings';
import type { BoughtPlan } from '../plan';

export const gateway = {
	voiceSession: commands.voiceSession,
	googleClient: commands.googleClient,
	signIn: (provider: 'google', token: string) =>
		commands.signIn(provider, token),
	setSession: commands.setSession,
	/** Rejects with `signed-out` if nobody is signed in. */
	handOverPlan: (plan: BoughtPlan) => commands.handOverPlan(plan),
};
