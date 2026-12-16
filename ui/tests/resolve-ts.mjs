// The interface's modules import each other without extensions, as its
// bundler lets them, and so does TanStack AI's Svelte package: this tries
// `.ts`, then `.js`, when a relative import is not found as written. And Svelte compiles what has runes in it, as the bundler has
// it do: components, and modules named `.svelte.ts` or `.svelte.js`.
import { readFileSync } from 'node:fs';
import { registerHooks, stripTypeScriptTypes } from 'node:module';
import { fileURLToPath } from 'node:url';
import { compile, compileModule } from 'svelte/compiler';

registerHooks({
	resolve(specifier, context, nextResolve) {
		try {
			return nextResolve(specifier, context);
		} catch (error) {
			if (!specifier.startsWith('.')) throw error;
			try {
				return nextResolve(`${specifier}.ts`, context);
			} catch {
				return nextResolve(`${specifier}.js`, context);
			}
		}
	},
	load(url, context, nextLoad) {
		const isModule = /\.svelte\.[jt]s$/.test(url);
		if (!isModule && !url.endsWith('.svelte')) return nextLoad(url, context);
		const filename = fileURLToPath(url);
		let source = readFileSync(filename, 'utf8');
		if (url.endsWith('.ts')) source = stripTypeScriptTypes(source);
		const options = { generate: 'client', filename };
		const { js } = isModule
			? compileModule(source, options)
			: compile(source, options);
		return { format: 'module', source: js.code, shortCircuit: true };
	},
});
