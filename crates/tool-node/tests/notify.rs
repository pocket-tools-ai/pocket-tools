mod fixtures;

use fixtures::{op, word_list};
use sandbox::{NoLookups, QuickJsSandbox};
use serde_json::json;
use tool::{LargeIcon, NotifyError};

#[test]
fn shows_what_the_tool_returns() {
    let tool = word_list(false, &[]);
    let word = op("add-word", json!({ "word": "poma" }));
    let notification = tool
        .notify(
            "words",
            &word,
            &QuickJsSandbox::default(),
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
    let shown = tool.notify(
        "words",
        &word,
        &QuickJsSandbox::default(),
        &NoLookups,
        "marta",
    );
    assert_eq!(shown, Ok(None));
}

#[test]
fn an_op_type_without_notify_shows_nothing() {
    let tool = word_list(false, &[]);
    let learned = op("mark-learned", json!({ "word": "x" }));
    let shown = tool.notify(
        "words",
        &learned,
        &QuickJsSandbox::default(),
        &NoLookups,
        "guillem",
    );
    assert_eq!(shown, Ok(None));
}

#[test]
fn a_malformed_notification_is_an_error() {
    let tool = word_list(false, &[]);
    let word = op("add-word", json!({ "word": "trencat" }));
    let shown = tool.notify(
        "words",
        &word,
        &QuickJsSandbox::default(),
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
    let notification = tool
        .notify(
            "words",
            &op("add-member", json!({})),
            &QuickJsSandbox::default(),
            &NoLookups,
            "guillem",
        )
        .unwrap()
        .unwrap();
    assert_eq!(notification.body, "Algú ha entrat");
}
