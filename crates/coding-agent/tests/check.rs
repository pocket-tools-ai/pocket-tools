use std::collections::BTreeMap;

use coding_agent::check;
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tool::ToolBundle;

fn problems_with(files: &[(&str, &str)]) -> Vec<String> {
    let base = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object" }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return true; }",
        ),
    ];
    let mut all: BTreeMap<String, Vec<u8>> = base
        .iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    for (path, contents) in files {
        all.insert(path.to_string(), contents.as_bytes().to_vec());
    }
    check(
        &ToolBundle::new(all).unwrap(),
        &JsonSchemaValidator::default(),
        &QuickJsSandbox::default(),
    )
}

#[test]
fn a_sound_tool_has_no_problems() {
    assert_eq!(problems_with(&[]), Vec::<String>::new());
}

#[test]
fn check_names_what_is_broken() {
    let broken_js = problems_with(&[(
        "topics/items/ops/add-item/validate.js",
        "export function validate( {",
    )]);
    assert_eq!(broken_js.len(), 1);
    assert!(broken_js[0].starts_with("topics/items/ops/add-item/validate.js"));

    let broken_schema = problems_with(&[(
        "topics/items/ops/add-item/schema.json",
        r#"{ "type": "no-such-type" }"#,
    )]);
    assert!(broken_schema[0].starts_with("topics/items/ops/add-item/schema.json"));

    let wrong_export = problems_with(&[(
        "topics/items/ops/add-item/validate.js",
        "export const validate = 3;",
    )]);
    assert!(wrong_export[0].contains("does not export a function"));

    assert_eq!(problems_with(&[("manifest.json", "{ not json")]).len(), 1);
}
