// Who is signed in. People sign in with the phone's own sheet, and the
// agent gateway gives a session for the token that sheet hands over. The
// session goes with every call to the tool editor's models, and is kept
// here for the next time the app starts.
import { signIn as signInWithGoogle } from '@choochmeque/tauri-plugin-google-auth-api';

import { backend } from './backend';

const KEPT = 'agent-gateway-session';

function keep(session: string | null) {
	try {
		if (session) localStorage.setItem(KEPT, session);
		else localStorage.removeItem(KEPT);
	} catch {
		// Kept for as long as the app runs, then.
	}
}

/** Has the calls to the models carry the session kept from an earlier
 * sign-in. Resolves with whether there is one. */
export async function resumeSession(): Promise<boolean> {
	let session: string | null = null;
	try {
		session = localStorage.getItem(KEPT);
	} catch {
		// Nothing was kept.
	}
	await backend.gateway.setSession(session);
	return session !== null;
}

/** The session ran out: nobody is signed in any more. */
export async function forgetSession() {
	keep(null);
	await backend.gateway.setSession(null);
}

/** Signs in with Google: in the phone's own sheet, or on a computer in the
 * browser. Rejects if nobody did. */
export async function signIn(): Promise<void> {
	const client = await backend.gateway.googleClient();
	if (!client) throw new Error('This build signs nobody in');
	const { idToken } = await signInWithGoogle({
		clientId: client.id,
		clientSecret: client.secret ?? undefined,
		scopes: ['openid'],
	});
	if (!idToken) throw new Error('Google gave no token');
	keep(await backend.gateway.signIn('google', idToken));
}
