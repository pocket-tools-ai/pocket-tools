// The person renames the tool in the app, without this file.
const manifest = await (await fetch('./manifest.json')).json();
document.title = manifest.name;
document.getElementById('title').textContent = manifest.name;
