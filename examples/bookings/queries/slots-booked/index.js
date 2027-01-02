// Each slot has a queue: whoever booked it first has it, and the next one has
// it once they cancel. Two people may book it before either sees the other's,
// and with the same operations every device works out the same queue.
export function query(_input, ctx) {
	const things = new Map();
	const booked = new Map();
	const queues = new Map();
	const queueOf = ({ thing, day, start }) => {
		const key = [thing, day, start].join();
		return queues.get(key) ?? queues.set(key, new Map()).get(key);
	};
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('bookings'))) {
		if (type === 'add-thing') things.set(hash, { ...payload, name: payload.name.trim(), hash, author });
		if (type === 'remove-thing') things.delete(payload.thing);
		if (type === 'book-slot') {
			booked.set(hash, payload);
			// Booked twice, by a second tap, it is still one: cancelling frees it.
			const queue = queueOf(payload);
			if (![...queue.values()].includes(author)) queue.set(hash, author);
		}
		if (type === 'cancel-booking') queueOf(booked.get(payload.booking)).delete(payload.booking);
	}
	const bookings = [...queues.values()].flatMap(queue => {
		const [holder] = queue.values();
		return [...queue].flatMap(([hash, author], place) => {
			const { thing, day, start } = booked.get(hash);
			return things.has(thing) ? [{ hash, author, holder, isNext: place === 1, thing: things.get(thing), day, start }] : [];
		});
	});
	return { things: [...things.values()], bookings };
}
