const plainText = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();

const known = ({ hash, name, quantity, unit, expires }) => ({ id: hash, name, quantity, ...(unit !== 'unitats' && { unit }), ...(expires && { expires }) });

export function query({ name = '', run_out = false }, ctx) {
	const wanted = plainText(name);
	const items = ctx.query('items').filter(item => item.quantity === 0 === run_out && plainText(item.name).includes(wanted));
	return { items: items.map(known) };
}
