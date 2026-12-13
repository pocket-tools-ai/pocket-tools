//! What a tool is before anything was asked of it: a name, an icon with its
//! first letter, and an empty screen for a phone with the name on top. The
//! first change request makes it into something.

use std::collections::BTreeMap;

use serde_json::json;
use tool::ToolBundle;

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn letter_icon(name: &str) -> String {
    let letter: String = name
        .trim()
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    let letter = escaped(&letter);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
	<rect width="128" height="128" rx="28" fill="#2f6f5e"/>
	<text x="64" y="64" text-anchor="middle" dominant-baseline="central" font-family="system-ui, sans-serif" font-size="72" font-weight="600" fill="#fff">{letter}</text>
</svg>
"##
    )
}

/// The files of a new tool called `name`. It is nobody's until installed.
pub fn blank(name: &str) -> ToolBundle {
    let shown = escaped(name);
    let manifest = json!({ "name": name, "icon": "icon.svg" });
    let icon = letter_icon(name);
    let index = format!(
        r#"<!doctype html>
<html>
	<head>
		<meta charset="utf-8" />
		<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
		<title>{shown}</title>
		<style>
			:root {{
				color-scheme: light dark;
				font-family: system-ui, sans-serif;
			}}
			body {{
				margin: 0;
				min-height: 100dvh;
				display: flex;
				flex-direction: column;
			}}
			header {{
				padding: calc(env(safe-area-inset-top) + 16px) 16px 16px;
				font-size: 20px;
				font-weight: 600;
			}}
			main {{
				flex: 1;
				padding: 16px;
			}}
		</style>
	</head>
	<body>
		<header>{shown}</header>
		<main></main>
		<script type="module">
			import * as tool from './__api.js';

			// The person renames the tool in the app, without this file.
			const manifest = await (await fetch('./manifest.json')).json();
			document.querySelector('header').textContent = manifest.name;
		</script>
	</body>
</html>
"#
    );
    let files: BTreeMap<String, Vec<u8>> = [
        ("manifest.json", format!("{manifest:#}\n")),
        ("icon.svg", icon),
        ("index.html", index),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.into_bytes()))
    .collect();
    ToolBundle::new(files).expect("its paths are plain")
}
