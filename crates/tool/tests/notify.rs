use serde_json::json;
use tool::{Author, LargeIcon, NoContext, NotifyError, Op, OpHash, Tool, ToolBundle};

/// A list of words that tells of each word someone else adds.
fn word_list(private: bool, extra_files: &[(&str, &str)]) -> Tool {
    let topic_config = format!(r#"{{ "private": {private} }}"#);
    let base = [
        ("manifest.json", r#"{ "name": "Paraules", "icon": "icon.svg" }"#),
        ("icon.svg", "<svg/>"),
        ("topics/words/topic.json", topic_config.as_str()),
        (
            "topics/words/ops/add-word/schema.json",
            r#"{ "type": "object", "required": ["word"] }"#,
        ),
        (
            "topics/words/ops/add-word/validate.js",
            "export function validate(op) { return op.payload.word.trim().length > 0; }",
        ),
        (
            "topics/words/ops/add-word/notify.js",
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
            "topics/words/ops/mark-learned/schema.json",
            r#"{ "type": "object", "required": ["word"] }"#,
        ),
        (
            "topics/words/ops/mark-learned/validate.js",
            "export function validate(op, ctx) { return ctx.get(op.payload.word) !== null; }",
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

/// An operation Marta wrote under `tool`'s rules.
fn op(tool: &Tool, op_type: &str, payload: serde_json::Value) -> Op {
    Op {
        hash: OpHash::of(b"op-hash"),
        author: marta(),
        timestamp: 1,
        op_type: op_type.to_string(),
        payload,
        blobs: Vec::new(),
        rules: tool.rules_hash(),
    }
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
        "topics/words/ops/add-member/notify.js",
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
            &[("topics/words/ops/mark-learned/notify.js", &notify)],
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
