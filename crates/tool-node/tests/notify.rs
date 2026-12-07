mod fixtures;

use fixtures::{op, word_list};
use sandbox::{HostLookups, Sandbox};
use sandbox::{NoLookups, QuickJsSandbox};
use serde_json::json;
use tool::{LargeIcon, Notification, NotifyError, Tool};
use tool_node::Op;

fn notify(
    tool: &Tool,
    sandbox: &dyn Sandbox,
    topic_type: &str,
    op: &Op,
    past: &dyn HostLookups,
    me: &str,
) -> Result<Option<Notification>, NotifyError> {
    tool.notify(topic_type, op.for_rules(), sandbox, past, me)
}

#[test]
fn shows_what_the_tool_returns() {
    let tool = word_list(false, &[]);
    let word = op("add-word", json!({ "word": "poma" }));
    let notification = notify(
        &tool,
        &QuickJsSandbox::default(),
        "words",
        &word,
        &NoLookups,
        "guillem",
    )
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
    let word = op("add-word", json!({ "word": "poma" }));
    let shown = notify(
        &tool,
        &QuickJsSandbox::default(),
        "words",
        &word,
        &NoLookups,
        "marta",
    );
    assert_eq!(shown, Ok(None));
}

#[test]
fn an_op_type_without_notify_shows_nothing() {
    let tool = word_list(false, &[]);
    let learned = op("mark-learned", json!({ "word": "x" }));
    let shown = notify(
        &tool,
        &QuickJsSandbox::default(),
        "words",
        &learned,
        &NoLookups,
        "guillem",
    );
    assert_eq!(shown, Ok(None));
}

#[test]
fn a_malformed_notification_is_an_error() {
    let tool = word_list(false, &[]);
    let word = op("add-word", json!({ "word": "trencat" }));
    let shown = notify(
        &tool,
        &QuickJsSandbox::default(),
        "words",
        &word,
        &NoLookups,
        "guillem",
    );
    assert!(matches!(shown, Err(NotifyError::NotANotification(_))));
}

#[test]
fn a_tool_can_notify_group_ops() {
    let joined = [(
        "topics/words/ops/add-member/notify.js",
        "export function notify() { return { title: 'Paraules', body: 'Algú ha entrat' }; }",
    )];
    let tool = word_list(true, &joined);
    let notification = notify(
        &tool,
        &QuickJsSandbox::default(),
        "words",
        &op("add-member", json!({})),
        &NoLookups,
        "guillem",
    )
    .unwrap()
    .unwrap();
    assert_eq!(notification.body, "Algú ha entrat");
}
