import { chooseAnswerers, confirmChange } from './ConnectionSheet.svelte';
import type {
	Answerers,
	CallOutcome,
	Choice,
	HowMany,
	Target,
	Value,
} from './bindings';
import { commands } from './bindings';
import { mutate } from './queries/client';

/** Who else to ask before a tool's question is answered: nobody, for a page
 * no one is looking at. */
export interface Person {
	choose(choice: Choice): Promise<Answerers | undefined>;
	confirm(title: string, answering: string): Promise<boolean>;
}

export const thePerson: Person = {
	choose: chooseAnswerers,
	confirm: confirmChange,
};

const choosing = new Map<string, Promise<boolean>>();

/** Whether the person decided. Two calls that wait on the same question are
 * one dialog. */
function decide(person: Person, choice: Choice): Promise<boolean> {
	const key = JSON.stringify(choice.question);
	const deciding =
		choosing.get(key) ??
		(async () => {
			const answerers = await person.choose(choice);
			if (!answerers) return false;
			await mutate(commands.setAnswerers(choice.question, answerers));
			return true;
		})().finally(() => choosing.delete(key));
	choosing.set(key, deciding);
	return deciding;
}

/** What a tool on show asks of the person's other tools, with what the
 * person has to say of it first. */
export class OtherTools {
	private target: Target;
	private person?: Person;
	/** Closed without deciding: not asked again while the tool is on show. */
	private leftForLater = new Set<string>();

	constructor(target: Target, person?: Person) {
		this.target = target;
		this.person = person;
	}

	async call(howMany: HowMany, name: string, input: Value): Promise<unknown> {
		const nobody = howMany === 'all' ? [] : null;
		let confirmed = false;
		for (;;) {
			const outcome: CallOutcome = await commands.callOtherTools(
				this.target,
				howMany,
				name,
				input,
				confirmed,
			);
			if (outcome.kind === 'answered') return outcome.value;
			if (!this.person) return nobody;
			if (outcome.kind === 'confirmationNeeded') {
				confirmed = await this.person.confirm(outcome.title, outcome.answering);
				if (!confirmed) return nobody;
				continue;
			}
			const key = JSON.stringify(outcome.choice.question);
			if (this.leftForLater.has(key)) return nobody;
			if (!(await decide(this.person, outcome.choice))) {
				this.leftForLater.add(key);
				return nobody;
			}
		}
	}
}
