import { confirmDestructive, escaped, write } from './lib/screens.js';

export const titleOf = document => document.title || 'Sense títol';

export const renameDocument = (document, title) => write('rename-document', { document, title });

export const askToRemoveDocument = (document, onRemoved = () => {}) =>
	confirmDestructive({
		title: 'Esborrar-lo?',
		text: `Ningú més podrà llegir «${escaped(titleOf(document))}».`,
		action: 'Esborra',
		onConfirm: async () => {
			if (await write('remove-document', { document: document.hash })) onRemoved();
		},
	});
