//! What a tool is before anything was asked of it: a name, an icon with its
//! first letter, and a page that shows the name. The first change request
//! starts it from a template.

use std::collections::BTreeMap;

use serde_json::json;
use tool::ToolBundle;

const MANIFEST: &str = "manifest.json";
const ICON: &str = "icon.svg";
/// The files that say what the tool is called, which starting from a
/// template keeps.
pub(crate) const NAMING: [&str; 2] = [MANIFEST, ICON];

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

// Neither names the tool, so that a renamed blank tool is still blank.
const INDEX: &str = r#"<!doctype html>
<html>
	<head>
		<meta charset="utf-8" />
		<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
		<style>
			:root {
				color-scheme: light dark;
				font-family: system-ui, sans-serif;
			}
			body {
				margin: 0;
				min-height: 100vh;
				display: grid;
				place-items: center;
			}
		</style>
	</head>
	<body>
		<h1 id="title"></h1>
		<script type="module" src="app.js"></script>
	</body>
</html>
"#;
const APP: &str = r#"// The person renames the tool in the app, without this file.
const manifest = await (await fetch('./manifest.json')).json();
document.title = manifest.name;
document.getElementById('title').textContent = manifest.name;
"#;

/// The files of a new tool called `name`. It is nobody's until installed.
pub fn blank(name: &str) -> ToolBundle {
    let manifest = json!({ "name": name, "icon": ICON });
    let files: BTreeMap<String, Vec<u8>> = [
        (MANIFEST, format!("{manifest:#}\n")),
        (ICON, letter_icon(name)),
        ("index.html", INDEX.to_string()),
        ("app.js", APP.to_string()),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.into_bytes()))
    .collect();
    ToolBundle::new(files).expect("its paths are plain")
}

/// Whether nothing was made of the tool yet, whatever it was named since.
pub(crate) fn is_blank(files: &ToolBundle) -> bool {
    let made = |files: &ToolBundle| -> Vec<(String, Vec<u8>)> {
        files
            .files()
            .iter()
            .filter(|(path, _)| !NAMING.contains(&path.as_str()))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .collect()
    };
    made(files) == made(&blank(""))
}
