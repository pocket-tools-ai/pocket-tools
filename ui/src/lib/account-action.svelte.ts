import { messageOf } from './errors';

/** One thing at a time that the person asked for, such as signing in or
 * buying the plan, and why the last one did not work. */
export class AccountAction {
	busy = $state(false);
	failure = $state('');

	/** Does it, and says whether it worked; says why not under `failed`. */
	async run(doing: () => Promise<boolean>, failed: string): Promise<boolean> {
		this.busy = true;
		this.failure = '';
		try {
			if (await doing()) return true;
			this.failure = failed;
		} catch (error) {
			this.failure = `${failed} (${messageOf(error)})`;
		} finally {
			this.busy = false;
		}
		return false;
	}
}

export const trueOnceDone = (doing: () => Promise<void>) => () =>
	doing().then(() => true);
