import { messageOf } from './errors';

/** One thing at a time that the person asked for, such as signing in or
 * buying the plan, and why the last one did not work. */
export class Attempts {
	busy = $state(false);
	told = $state('');

	/** Does it, and says whether it worked; says why not under `failed`. */
	async attempt(
		doing: () => Promise<boolean>,
		failed: string,
	): Promise<boolean> {
		this.busy = true;
		this.told = '';
		try {
			if (await doing()) return true;
			this.told = failed;
		} catch (error) {
			this.told = `${failed} (${messageOf(error)})`;
		} finally {
			this.busy = false;
		}
		return false;
	}
}

export const done = (doing: () => Promise<void>) => () =>
	doing().then(() => true);
