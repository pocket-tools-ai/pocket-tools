import { fetch } from '@tauri-apps/plugin-http';

import type { Provider } from '../account';
import { commands } from '../bindings';
import { byMessage } from '../errors';
import type { BoughtPlan } from '../plan';
import { mutate } from '../queries/client';

export const gateway = {
	codingSession: commands.codingSession,
	/** What the coding model is called with: the app's own, past what the
	 * webview may fetch. */
	fetch: fetch as typeof globalThis.fetch,
	// The tool editor's voice tells its failures apart by their message.
	voiceSession: () => byMessage(commands.voiceSession()),
	googleClient: commands.googleClient,
	signIn: (provider: Provider, token: string) =>
		mutate(commands.signIn(provider, token)),
	setSession: (session: string | null) => mutate(commands.setSession(session)),
	/** Rejects as `signedOut` if nobody is signed in. */
	handOverPlan: (plan: BoughtPlan) => mutate(commands.handOverPlan(plan)),
};
