/**
 * Framework7's inputs type their `oninput` as taking no arguments, though
 * they pass the DOM event through.
 */
export function onInputValue(setValue: (value: string) => void): () => void {
	const handleInput = (event: Event) =>
		setValue((event.target as HTMLInputElement | HTMLTextAreaElement).value);
	return handleInput as () => void;
}
