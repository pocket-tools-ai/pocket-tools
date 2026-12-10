// The interface's modules import each other without extensions, as its
// bundler lets them. Node wants them: this tries `.ts` when a relative
// import is not found as written.
import { registerHooks } from 'node:module';

registerHooks({
	resolve(specifier, context, nextResolve) {
		try {
			return nextResolve(specifier, context);
		} catch (error) {
			if (!specifier.startsWith('.')) throw error;
			return nextResolve(`${specifier}.ts`, context);
		}
	},
});
