//! What a tool is before anything was asked of it: a name, an icon with its
//! first letter, and an empty Framework7 page: the name in a navbar over a
//! list. The first change request makes it into something.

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
		<link rel="stylesheet" href="__framework7/framework7.css" />
	</head>
	<body>
		<div id="app">
			<div class="view view-main">
				<div class="page">
					<div class="navbar">
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="title" id="title">{shown}</div>
						</div>
					</div>
					<div class="page-content">
						<div class="list list-strong inset list-dividers">
							<ul id="list"></ul>
						</div>
					</div>
				</div>
			</div>
		</div>
		<script type="module" src="app.js"></script>
	</body>
</html>
"#
    );
    let app = r#"import Framework7 from './__framework7/framework7.js';

const app = new Framework7();

// The person renames the tool in the app, without this file.
const manifest = await (await fetch('./manifest.json')).json();
document.getElementById('title').textContent = manifest.name;
"#
    .to_string();
    let files: BTreeMap<String, Vec<u8>> = [
        ("manifest.json", format!("{manifest:#}\n")),
        ("icon.svg", icon),
        ("index.html", index),
        ("app.js", app),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.into_bytes()))
    .collect();
    ToolBundle::new(files).expect("its paths are plain")
}
