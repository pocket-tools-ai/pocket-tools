use serde_json::json;
use tool::{Author, LargeIcon, NoContext, NotifyError, Op, OpHash, Tool, ToolBundle, WrittenOp};

/// A list of words that tells of each word someone else adds.
fn word_list(private: bool, extra_files: &[(&str, &str)]) -> Tool {
    let topic_config = format!(r#"{{ "private": {private} }}"#);
    let base = [
        ("view/ui/manifest.json", r#"{ "name": "Paraules", "icon": "icon.svg" }"#),
        ("view/ui/icon.svg", "<svg/>"),
        ("rules/topics/words/topic.json", topic_config.as_str()),
        (
            "rules/topics/words/ops/add-word/schema.json",
            r#"{ "type": "object", "required": ["word"] }"#,
        ),
        (
            "rules/topics/words/ops/add-word/validate.js",
            "export function validate(op) { return op.payload.word.trim().length > 0; }",
        ),
        (
            "view/notifications/words/add-word.js",
            "export function notify(op, ctx) {
                if (op.author === ctx.me) return null;
                if (op.payload.word === 'trencat') return { heading: 'no body or title' };
                return {
                    title: 'Paraules',
                    body: op.payload.word,
                    largeIcon: { letterTile: { text: 'P', backgroundColor: '#fff', textColor: '#000' } },
                };
            }",
        ),
        (
            "rules/topics/words/ops/mark-learned/schema.json",
            r#"{ "type": "object", "required": ["word"] }"#,
        ),
        (
            "rules/topics/words/ops/mark-learned/validate.js",
            "export function validate(op, ctx) { return ctx.get(op.payload.word).type === 'add-word'; }",
        ),
    ];
    let files = base
        .iter()
        .chain(extra_files)
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    ToolBundle::new(files)
        .unwrap()
        .made_by_stand_in("the author")
        .compile()
        .unwrap()
}

/// An operation Marta signed under `tool`'s rules.
fn op(tool: &Tool, op_type: &str, payload: serde_json::Value) -> Op {
    Op {
        hash: OpHash::of(payload.to_string().as_bytes()),
        timestamp: 1_700_000_000_000_000,
        written: WrittenOp {
            author: marta(),
            op_type: op_type.to_string(),
            payload,
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        },
    }
}

#[test]
fn sees_what_the_signature_gave_the_operation() {
    let signed = [(
        "view/notifications/words/mark-learned.js",
        "export function notify(op) { return { title: op.hash, body: String(op.timestamp) }; }",
    )];
    let tool = word_list(false, &signed);
    let learned = op(&tool, "mark-learned", json!({ "word": "x" }));
    let shown = tool
        .notify("words", &learned, &NoContext, &guillem())
        .unwrap()
        .unwrap();
    assert_eq!(shown.title, learned.hash.to_string());
    assert_eq!(shown.body, learned.timestamp.to_string());
}

#[test]
fn notifications_are_not_rules() {
    let tool = word_list(false, &[]);
    let quieter = word_list(
        false,
        &[(
            "view/notifications/words/add-word.js",
            "export function notify() { return null; }",
        )],
    );
    let louder = word_list(
        false,
        &[(
            "view/notifications/words/mark-learned.js",
            "export function notify() { return { title: 'Paraules', body: 'Apresa' }; }",
        )],
    );
    assert_eq!(quieter.rules_hash(), tool.rules_hash());
    assert_eq!(louder.rules_hash(), tool.rules_hash());

    // What was written under earlier rules is shown by today's notification.
    let later = ToolBundle::new(
        tool.files()
            .iter()
            .filter(|(path, _)| !path.starts_with("genesis.json"))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .chain([(
                "view/notifications/words/add-word.js".to_string(),
                b"export function notify() { return { title: 'Ara', body: 'nou' }; }".to_vec(),
            )])
            .chain([(
                "rules/topics/words/ops/add-word/validate.js".to_string(),
                b"export function validate(op) { return op.payload.word.length < 9; }".to_vec(),
            )])
            .collect(),
    )
    .unwrap()
    .as_version_after(&tool)
    .compile()
    .unwrap();
    assert!(
        later
            .files()
            .keys()
            .all(|path| !(path.starts_with("history/") && path.contains("notif")))
    );
    let earlier = op(&tool, "add-word", json!({ "word": "poma" }));
    let shown = later
        .notify("words", &earlier, &NoContext, &guillem())
        .unwrap()
        .unwrap();
    assert_eq!(shown.title, "Ara");
}

fn marta() -> Author {
    Author::stand_in("marta")
}

fn guillem() -> Author {
    Author::stand_in("guillem")
}

#[test]
fn shows_what_the_tool_returns() {
    let tool = word_list(false, &[]);
    let word = op(&tool, "add-word", json!({ "word": "poma" }));
    let notification = tool
        .notify("words", &word, &NoContext, &guillem())
        .unwrap()
        .unwrap();
    assert_eq!(notification.title, "Paraules");
    assert_eq!(notification.body, "poma");
    assert!(matches!(
        notification.large_icon,
        Some(LargeIcon::LetterTile(_))
    ));
}

#[test]
fn can_stay_silent_for_your_own_ops() {
    let tool = word_list(false, &[]);
    let word = op(&tool, "add-word", json!({ "word": "poma" }));
    let shown = tool.notify("words", &word, &NoContext, &marta());
    assert_eq!(shown, Ok(None));
}

#[test]
fn an_op_type_without_notify_shows_nothing() {
    let tool = word_list(false, &[]);
    let learned = op(&tool, "mark-learned", json!({ "word": "x" }));
    let shown = tool.notify("words", &learned, &NoContext, &guillem());
    assert_eq!(shown, Ok(None));
}

#[test]
fn a_malformed_notification_is_an_error() {
    let tool = word_list(false, &[]);
    let word = op(&tool, "add-word", json!({ "word": "trencat" }));
    let shown = tool.notify("words", &word, &NoContext, &guillem());
    assert!(matches!(shown, Err(NotifyError::NotANotification(_))));
}

#[test]
fn a_tool_can_notify_group_ops() {
    let joined = [(
        "view/notifications/words/add-member.js",
        "export function notify() { return { title: 'Paraules', body: 'Algú ha entrat' }; }",
    )];
    let tool = word_list(true, &joined);
    let notification = tool
        .notify(
            "words",
            &op(&tool, "add-member", json!({})),
            &NoContext,
            &guillem(),
        )
        .unwrap()
        .unwrap();
    assert_eq!(notification.body, "Algú ha entrat");
}

#[test]
fn an_icon_names_a_blob_by_its_hash() {
    let pictured = |blob: serde_json::Value| {
        let notify = format!(
            "export function notify() {{ return {{ title: 'Paraules', body: 'poma', largeIcon: {{ blob: {blob} }} }}; }}"
        );
        let tool = word_list(
            false,
            &[("view/notifications/words/mark-learned.js", &notify)],
        );
        let learned = op(&tool, "mark-learned", json!({ "word": "x" }));
        tool.notify("words", &learned, &NoContext, &guillem())
    };
    let picture = tool::BlobHash::of(b"a picture");
    let shown = pictured(json!(picture)).unwrap().unwrap();
    assert_eq!(shown.large_icon, Some(LargeIcon::Blob(picture)));
    assert!(matches!(
        pictured(json!("a picture")),
        Err(NotifyError::NotANotification(_))
    ));
}
