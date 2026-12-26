import { signIn as signInWithGoogle } from '@choochmeque/tauri-plugin-google-auth-api';
import { invoke } from '@tauri-apps/api/core';

import { commands } from './bindings';
import { signInWithToken } from './gateway';

export type Provider = 'google' | 'apple';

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

// By name: the plugin's own package would be one more dependency for one call.
// Neither name nor email is asked for, as the gateway keeps none.
async function appleToken(): Promise<string> {
	const { identityToken } = await invoke<AppleIdCredential>(
		'plugin:sign-in-with-apple|get_apple_id_credential',
		{ payload: { scope: [] } },
	);
	if (!identityToken) throw new Error('Apple gave no token');
	return identityToken;
}
