// Tools have no build step and no network, so the app template carries its
// libraries as plain files. Run after bumping framework7 or signalium.
import { copyFileSync } from 'node:fs';
import path from 'node:path';
import { build } from 'vite';

const nodeModules = path.resolve(import.meta.dirname, '../node_modules');
const libDir = path.resolve(
	import.meta.dirname,
	'../../toolkit/templates/app/lib',
);
const framework7Dir = path.join(nodeModules, 'framework7');

for (const file of ['framework7-bundle.min.js', 'framework7-bundle.min.css']) {
	copyFileSync(path.join(framework7Dir, file), path.join(libDir, file));
}

await build({
	configFile: false,
	logLevel: 'warn',
	define: { 'process.env.NODE_ENV': '"production"' },
	build: {
		outDir: libDir,
		emptyOutDir: false,
		minify: true,
		lib: {
			entry: path.join(nodeModules, 'signalium/dist/esm/production/index.js'),
			formats: ['es'],
			fileName: () => 'signalium.js',
		},
	},
});
