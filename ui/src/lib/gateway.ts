// The agent gateway, which holds the keys of the tool editor's models, as
// the interface calls it: who is signed in there, what their plan has left,
// and where the models answer. The session the gateway gave whoever signed
// in goes with every call, and is kept on the device across restarts.
import { queryOptions } from '@tanstack/svelte-query';
import { isTauri } from '@tauri-apps/api/core';
import { fetch as fetchThroughTheApp } from '@tauri-apps/plugin-http';
import { LazyStore } from '@tauri-apps/plugin-store';

import type { Provider } from './account';
import { commands } from './bindings';
import type { BoughtPlan } from './plan';
import { queryClient } from './queries/client';

/** How long the gateway may take to sign someone in or take a plan. */
const REQUEST_TIMEOUT_MS = 30_000;

const account = new LazyStore('account.json');
const CREDITS = ['credits'] as const;

/** What the gateway refuses a call for that the person can give: someone
 * signed in, or a plan with credits left. */
export type GatewayRefusalReason = 'signedOut' | 'unpaid';

/** `status` is the HTTP status the gateway refused with. A talk's socket
 * closes with 4000 more. */
export class GatewayRefused extends Error {
	readonly status: number;

	constructor(status: number, words: string) {
		super(words);
		this.status = status;
	}
}

export class NoGateway extends Error {
	constructor() {
		super("this build has no agent gateway to reach the editor's models");
	}
}

/** Read from the status of whatever failed: the gateway's own refusals, and
 * the coding model's client's. */
export function refusedOf(error: unknown): GatewayRefusalReason | undefined {
	const status = (error as { status?: unknown } | null | undefined)?.status;
	if (status === 401) return 'signedOut';
	if (status === 402) return 'unpaid';
	return undefined;
}

// The app's own fetch reaches the gateway past what the webview may fetch.
// Outside the app, as in the interface's tests, there is only the global one.
export const fetchGateway: typeof fetch = isTauri()
	? (fetchThroughTheApp as typeof fetch)
	: fetch;

/** Where the gateway answers, and the session every call to it goes with:
 * none while nobody is signed in. */
export interface GatewaySession {
	url: string;
	session: string | null;
}

export async function gatewaySession(): Promise<GatewaySession> {
	const [url, session] = await Promise.all([
		commands.gatewayUrl(),
		account.get<string>('session'),
	]);
	if (!url) throw new NoGateway();
	return { url: url.replace(/\/$/, ''), session: session ?? null };
}

async function ask<T>(path: string, body?: object): Promise<T> {
	const { url, session } = await gatewaySession();
	const headers: Record<string, string> = {};
	if (session) headers.authorization = `Bearer ${session}`;
	if (body) headers['content-type'] = 'application/json';
	const answer = await fetchGateway(`${url}${path}`, {
		method: body ? 'POST' : 'GET',
		headers,
		body: body && JSON.stringify(body),
		signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
	});
	const said = await answer.json().catch(() => ({}));
	if (!answer.ok)
		throw new GatewayRefused(
			answer.status,
			said.error ?? 'the agent gateway refused',
		);
	return said;
}

/** The session the gateway gave whoever signed in, or none. */
export async function saveSession(session: string | null) {
	if (session) await account.set('session', session);
	else await account.delete('session');
	await account.save();
	await queryClient.invalidateQueries({ queryKey: CREDITS });
}

/** Signs in whoever `provider`'s own sheet gave `token` for. */
export async function signInWithToken(provider: Provider, token: string) {
	const { session } = await ask<{ session: string }>('/session', {
		provider,
		token,
	});
	await saveSession(session);
}

/** The session ran out, or the person signed out: nobody is signed in any
 * more. */
export const signOut = () => saveSession(null);

/** Hands over the plan this phone's store sold, for whoever is signed in.
 * Rejects as `signedOut` if nobody is. */
export async function handOverPlan(plan: BoughtPlan) {
	await ask('/purchases', plan);
	await queryClient.invalidateQueries({ queryKey: CREDITS });
}

/** `renews` is in milliseconds since the epoch; none without a plan that
 * renews. */
export interface Credits {
	left: number;
	renews: number | null;
}

export const creditsQuery = () =>
	queryOptions({
		queryKey: CREDITS,
		queryFn: () => ask<Credits>('/credits'),
		// Each call to the models spends them, with nothing to tell of it.
		staleTime: 0,
	});
