use std::collections::BTreeMap;

use serde_json::json;
use tool::{
    MigrationError, MigrationInput, Op, Origin, Tool, ToolBundle, TopicRef, migration_checksum,
};

fn tool_with(migrate: &str) -> Tool {
    let files: BTreeMap<String, Vec<u8>> = [
        (
            "manifest.json",
            r#"{ "name": "Llista", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        ("topics/secrets/topic.json", r#"{ "private": true }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object" }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate() { return true; }",
        ),
        ("migrate.js", migrate),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect();
    ToolBundle::new(files).unwrap().compile().unwrap()
}

fn input(hash: &str, author: &str, origin: Option<Origin>) -> MigrationInput {
    MigrationInput {
        topic: TopicRef {
            topic_type: "items".to_string(),
            key: String::new(),
        },
        op: Op {
            hash: hash.to_string(),
            author: author.to_string(),
            timestamp: 0,
            op_type: "add-item".to_string(),
            payload: json!({ "text": "pa" }),
            deps: Vec::new(),
            origin,
        },
    }
}

#[test]
fn each_operation_becomes_what_migrate_returns_keeping_who_wrote_it() {
    let tool = tool_with(
        "export function migrate(op, ctx) { return [{ type: 'add-item', payload: { text: op.payload.text, by: op.author, at: ctx.topic.type } }]; }",
    );
    // One carried over before keeps pointing at where it was first written.
    let earlier = Origin {
        author: "anna".to_string(),
        hash: "first".to_string(),
    };
    let migrated = tool
        .migrate_ops(&[
            input("h1", "pere", None),
            input("h2", "owner", Some(earlier.clone())),
        ])
        .unwrap();
    assert_eq!(
        migrated[0].payload,
        json!({ "text": "pa", "by": "pere", "at": "items" })
    );
    assert_eq!(
        migrated[0].origin,
        Origin {
            author: "pere".to_string(),
            hash: "h1".to_string()
        }
    );
    assert_eq!(migrated[1].payload["by"], "anna");
    assert_eq!(migrated[1].origin, earlier);
    // The same operations always give the same checksum.
    assert_eq!(
        migration_checksum(&migrated),
        migration_checksum(&migrated.clone())
    );
    assert_ne!(
        migration_checksum(&migrated),
        migration_checksum(&migrated[..1])
    );
}

#[test]
fn migrate_may_drop_an_operation() {
    let tool = tool_with("export function migrate() { return null; }");
    assert!(
        tool.migrate_ops(&[input("h1", "pere", None)])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn an_operation_stays_in_its_topic() {
    for target in [
        "{ type: 'secrets', key: '' }",
        "{ type: 'nowhere', key: '' }",
        "{ type: 'items', key: 'elsewhere' }",
    ] {
        let tool = tool_with(&format!(
            "export function migrate(op) {{ return {{ type: 'add-item', payload: {{}}, topic: {target} }}; }}"
        ));
        assert!(
            tool.migrate_ops(&[input("h1", "pere", None)])
                .unwrap()
                .is_empty(),
            "{target}"
        );
    }
}

#[test]
fn what_migrate_chokes_on_is_left_behind_on_every_peer() {
    for script in [
        "export function migrate(op) { if (op.hash === 'h1') while (true) {} return { type: op.type, payload: op.payload }; }",
        "export function migrate(op) { if (op.hash === 'h1') return Array.from({ length: 17 }, () => ({ type: 'add-item', payload: {} })); return { type: op.type, payload: op.payload }; }",
        "export function migrate(op) { if (op.hash === 'h1') return 3; return { type: op.type, payload: op.payload }; }",
        "export function migrate(op) { if (op.hash === 'h1') throw new Error('no'); return { type: op.type, payload: op.payload }; }",
    ] {
        let tool = tool_with(script);
        let migrated = tool
            .migrate_ops(&[input("h1", "pere", None), input("h2", "anna", None)])
            .unwrap();
        let from: Vec<&str> = migrated.iter().map(|op| op.origin.hash.as_str()).collect();
        assert_eq!(from, vec!["h2"], "{script}");
    }
}

#[test]
fn a_migration_reads_only_so_much() {
    let tool = tool_with("export function migrate() { return null; }");
    let inputs: Vec<MigrationInput> = (0..=tool::MAX_MIGRATED_OPS)
        .map(|i| input(&i.to_string(), "pere", None))
        .collect();
    assert_eq!(tool.migrate_ops(&inputs), Err(MigrationError::TooMany));
}

#[test]
fn migrate_js_is_not_part_of_the_rules() {
    let one = tool_with("export function migrate() { return null; }");
    let other = tool_with("export function migrate(op) { return op; }");
    assert_eq!(one.rules_id(), other.rules_id());
    assert_ne!(
        one.clone().for_tool_key("a.b").network_id(),
        one.for_tool_key("a.c").network_id()
    );
}
