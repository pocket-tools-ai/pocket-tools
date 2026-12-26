// Who is signed in. People sign in with the phone's own sheet, and the
// agent gateway gives a session for the token that sheet hands over.
import { signIn as signInWithGoogle } from '@choochmeque/tauri-plugin-google-auth-api';
import { invoke } from '@tauri-apps/api/core';

import { commands } from './bindings';
import { signInWithToken } from './gateway';

export type Provider = 'google' | 'apple';

/** Signs in with Google, or with Apple on an iPhone: in the phone's own
 * sheet, or on a computer in the browser. Rejects if nobody did. */
export async function signIn(provider: Provider): Promise<void> {
	const token =
		provider === 'google' ? await googleToken() : await appleToken();
	await signInWithToken(provider, token);
}

async function googleToken(): Promise<string> {
	const client = await commands.googleClient();
	if (!client) throw new Error('This build signs nobody in');
	const { idToken } = await signInWithGoogle({
		clientId: client.id,
		clientSecret: client.secret ?? undefined,
		scopes: ['openid'],
	});
	if (!idToken) throw new Error('Google gave no token');
	return idToken;
}

type AppleIdCredential = { identityToken: string | null };

// Apple's own sheet, from tauri-plugin-sign-in-with-apple, whose command is
// called by name: its own package would be one more dependency for one
// call. Nothing but the token is asked for, and only the token is read: the
// gateway keeps nothing else.
async function appleToken(): Promise<string> {
	const { identityToken } = await invoke<AppleIdCredential>(
		'plugin:sign-in-with-apple|get_apple_id_credential',
		{ payload: { scope: [] } },
	);
	if (!identityToken) throw new Error('Apple gave no token');
	return identityToken;
}
