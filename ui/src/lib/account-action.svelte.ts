import { messageOf } from './errors';

export class AccountAction {
	busy = $state(false);
	failure = $state('');

	/** `refused` is told when `doing` gives `false`. */
	async run(
		doing: () => Promise<boolean | void>,
		failed: string,
		refused = failed,
	): Promise<boolean> {
		this.busy = true;
		this.failure = '';
		try {
			if ((await doing()) !== false) return true;
			this.failure = refused;
		} catch (error) {
			this.failure = `${failed} (${messageOf(error)})`;
		} finally {
			this.busy = false;
		}
		return false;
	}
}
