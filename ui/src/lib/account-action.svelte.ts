import { messageOf } from './errors';

export class AccountAction {
	busy = $state(false);
	failure = $state('');

	/** `doing` gives `false`, or rejects, when it did not work. */
	async run(
		doing: () => Promise<boolean | void>,
		failed: string,
	): Promise<boolean> {
		this.busy = true;
		this.failure = '';
		try {
			if ((await doing()) !== false) return true;
			this.failure = failed;
		} catch (error) {
			this.failure = `${failed} (${messageOf(error)})`;
		} finally {
			this.busy = false;
		}
		return false;
	}
}
