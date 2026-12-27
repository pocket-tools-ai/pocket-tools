import type { ShownDraft } from '../bindings';

/** What saving a merged customization does:
 * - `authorsVersion`: the author's version has it all, and all it proposed, so
 *   there is no customization any more.
 * - `proposedInstead`: under other rules it can only be proposed, and the
 *   author's version runs meanwhile.
 * - `customizedAndProposed`: it replaces the customization's proposals still
 *   waiting.
 * - `customized`: only the person has it. */
export type MergeSaveOutcome =
	'authorsVersion' | 'proposedInstead' | 'customizedAndProposed' | 'customized';

export function whatSavingTheMergeDoes({
	changed,
	changesRules,
	mergedCustomizationHasWaitingProposals,
}: Pick<
	ShownDraft,
	'changed' | 'changesRules' | 'mergedCustomizationHasWaitingProposals'
>): MergeSaveOutcome {
	if (!changed) return 'authorsVersion';
	if (changesRules) return 'proposedInstead';
	return mergedCustomizationHasWaitingProposals
		? 'customizedAndProposed'
		: 'customized';
}
