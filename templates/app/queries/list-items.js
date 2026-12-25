// What other tools may ask of this list through the AI engine, once the
// person allows it. The engine runs it apart from the screens, so it can't
// import app.js: it works the items out again, as itemsFrom there does.
export const name = 'elements_de_la_llista';
export const description = "Els elements de la llista: el text, si ja estan fets i qui els ha afegit.";

export function run(topics) {
	const ops = topics.items ?? [];
	const names = new Map();
	const byHash = new Map();
	for (const op of ops) {
		if (op.type === 'set-name') names.set(op.author, op.payload.name.trim());
		if (op.type === 'add-item') byHash.set(op.hash, { author: op.author, text: op.payload.text.trim(), fet: false });
	}
	for (const op of ops) {
		const item = byHash.get(op.payload.item);
		if (op.type === 'edit-item' && item) item.text = op.payload.text.trim();
		else if (op.type === 'check-item' && item) item.fet = op.payload.done;
		else if (op.type === 'remove-item') byHash.delete(op.payload.item);
	}
	return [...byHash.values()].map(({ author, text, fet }) => ({ text, fet, afegit_per: names.get(author) ?? 'algú' }));
}
