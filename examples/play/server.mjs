// Every example in a browser, as two people side by side: `node play/server.mjs`.
import { createReadStream, existsSync, readdirSync, statSync } from 'node:fs';
import http from 'node:http';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..');
const port = Number(process.env.PORT ?? 4180);
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' };

const tools = () => readdirSync(root).filter(folder => existsSync(path.join(root, folder, 'manifest.json')));

const page = () => `<!doctype html><meta charset="utf-8"><title>Examples</title>
<style>body{margin:0;font:15px system-ui;background:#ddd}nav{display:flex;gap:8px;padding:12px;flex-wrap:wrap}main{display:flex;gap:24px;justify-content:center}
iframe{border:0;border-radius:24px;width:390px;height:min(780px,calc(100vh - 110px));background:#fff}figure{margin:0;text-align:center}</style>
<nav><select id="tool">${tools().map(tool => `<option>${tool}</option>`).join('')}</select>
<select id="theme"><option value="ios">iOS</option><option value="md">Android</option></select><button id="restart">Start again</button></nav>
<main><figure>Marta<br><iframe id="marta"></iframe></figure><figure>Joan<br><iframe id="joan"></iframe></figure></main>
<script>
const at = id => document.getElementById(id);
[at('tool').value, at('theme').value] = (location.hash.slice(1) || at('tool').value + ',ios').split(',');
for (const who of ['marta', 'joan']) at(who).src = '/' + at('tool').value + '/?theme=' + at('theme').value + '&as=' + who;
const show = () => { location.hash = at('tool').value + ',' + at('theme').value; location.reload(); };
at('tool').onchange = at('theme').onchange = at('restart').onclick = show;
</script>`;

http
	.createServer((request, response) => {
		const { pathname } = new URL(request.url, 'http://localhost');
		if (pathname === '/') return response.writeHead(200, { 'content-type': 'text/html' }).end(page());
		const [, tool, ...rest] = pathname.split('/');
		const file = rest.join('/') || 'index.html';
		// What the stand-in has to load before it can run any of it.
		if (file === '__code.json') {
			const inTool = folder => (existsSync(path.join(root, tool, folder)) ? readdirSync(path.join(root, tool, folder), { recursive: true }).map(file => `${folder}/${file}`) : []);
			const code = ['queries', 'mutations', 'rules'].flatMap(inTool).filter(file => /\.(js|json)$/.test(file));
			return response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(code));
		}
		const from = { '__api.js': path.join(root, 'play/tool-api.js'), 'manifest.json': path.join(root, tool, 'manifest.json') }[file] ?? path.join(root, tool, /^(rules|queries|mutations)\//.test(file) ? '' : 'ui', file);
		if (!from.startsWith(root + path.sep) || !existsSync(from) || !statSync(from).isFile()) return response.writeHead(404).end();
		response.writeHead(200, { 'content-type': types[path.extname(from)] ?? 'application/octet-stream', 'cache-control': 'no-store' });
		createReadStream(from).pipe(response);
	})
	.listen(port, '127.0.0.1', () => console.log(`http://localhost:${port}`));
