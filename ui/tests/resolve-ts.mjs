// As the bundler does: relative imports need no extension, here and in TanStack
// AI's Svelte package, Svelte compiles what has runes in it, and a picture is
// its address.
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
		if (url.endsWith('.svg')) {
			const source = `export default ${JSON.stringify(url)}`;
			return { format: 'module', source, shortCircuit: true };
		}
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
