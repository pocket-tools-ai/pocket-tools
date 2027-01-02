// The page asks, and not the mutation that writes them: only there is Loro, to
// merge what each one wrote.
export function query({ original, from }, ctx) {
	try {
		return ctx.queryTool('export-documents', from ? { from } : {}, { tool: original });
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
		return null;
	}
}
