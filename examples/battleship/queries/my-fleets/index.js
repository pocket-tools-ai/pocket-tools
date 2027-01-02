// Usually in one topic: two devices that each started theirs make two.
export function query(_input, ctx) {
	const mine = ctx.listTopics().filter(({ kind, topicType }) => kind === 'space' && topicType === 'fleets');
	const kept = mine.flatMap(({ id }) => ctx.operationsInOrder(id));
	return Object.fromEntries(kept.map(({ payload: { fleet, ships, salt } }) => [fleet, { ships, salt }]));
}
