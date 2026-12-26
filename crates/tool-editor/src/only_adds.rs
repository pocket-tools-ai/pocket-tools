//! While one tool is edited, another can only be added to: functions it did
//! not have, and what goes with them in its scenarios and its `AGENTS.md`.
//! What it had, others may count on. For the rest, it has an editor of its
//! own.

use serde_json::{Map, Value};
use tool::ToolBundle;

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum NotAnAddition {
    #[error(
        "in another tool only new functions/<name>/ folders, scenarios.json and AGENTS.md can be written, not {0}"
    )]
    NotWritableInOtherTool(String),
    #[error(
        "that tool already has functions/{0}, and others may call it as it is: add another function beside it"
    )]
    AlreadyHasFunction(String),
    #[error(
        "in another tool {0} can only be added to: all that it had must stay as it was, in the same order"
    )]
    RemovesExistingContent(String),
}

/// Whether the file at `path`, which was changed from `before` to `after`,
/// only adds to the tool.
pub(crate) fn check_only_adds(
    before: &ToolBundle,
    after: &ToolBundle,
    path: &str,
) -> Result<(), NotAnAddition> {
    let had = before.files().get(path);
    let has = after.files().get(path).map(Vec::as_slice);
    let keeps_it_all = match path {
        "scenarios.json" => keeps_every_step(had, has.unwrap_or_default()),
        "AGENTS.md" => keeps_every_line(had, has.unwrap_or_default()),
        _ => return check_is_a_new_function(before, path),
    };
    if keeps_it_all {
        Ok(())
    } else {
        Err(NotAnAddition::RemovesExistingContent(path.to_string()))
    }
}

fn check_is_a_new_function(before: &ToolBundle, path: &str) -> Result<(), NotAnAddition> {
    let in_functions = path.strip_prefix("functions/");
    let Some((name, _)) = in_functions.and_then(|inside| inside.split_once('/')) else {
        return Err(NotAnAddition::NotWritableInOtherTool(path.to_string()));
    };
    let folder = format!("functions/{name}/");
    if before.files().keys().any(|had| had.starts_with(&folder)) {
        return Err(NotAnAddition::AlreadyHasFunction(name.to_string()));
    }
    Ok(())
}

/// The steps of each topic type begin with those it had. Later ones can't
/// change what those before them come to.
fn keeps_every_step(had: Option<&Vec<u8>>, has: &[u8]) -> bool {
    let steps_by_topic = |json: &[u8]| serde_json::from_slice::<Map<String, Value>>(json).ok();
    // What is no scenarios has nothing to keep.
    let Some(had) = had.and_then(|had| steps_by_topic(had)) else {
        return true;
    };
    let has = steps_by_topic(has).unwrap_or_default();
    had.iter().all(|(topic_type, had)| {
        match (
            had.as_array(),
            has.get(topic_type).and_then(Value::as_array),
        ) {
            (Some(had), Some(has)) => has.starts_with(had),
            _ => false,
        }
    })
}

fn keeps_every_line(had: Option<&Vec<u8>>, has: &[u8]) -> bool {
    let had = String::from_utf8_lossy(had.map_or(&[], Vec::as_slice));
    let has = String::from_utf8_lossy(has);
    let mut has = has.lines();
    had.lines().all(|line| has.any(|has| has == line))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(files: &[(&str, &str)]) -> ToolBundle {
        let files = files.iter();
        let files = files.map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()));
        ToolBundle::new(files.collect()).unwrap()
    }

    fn change(path: &str, had: &str, has: &str) -> Result<(), NotAnAddition> {
        check_only_adds(&tool(&[(path, had)]), &tool(&[(path, has)]), path)
    }

    fn takes_away(path: &str) -> Result<(), NotAnAddition> {
        Err(NotAnAddition::RemovesExistingContent(path.to_string()))
    }

    #[test]
    fn scenarios_can_only_get_more_steps() {
        let path = "scenarios.json";
        let had = r#"{ "items": [{ "type": "add" }] }"#;
        let more = r#"{"items": [{"type": "add"}, {"type": "drop"}], "meals": []}"#;
        assert_eq!(change(path, had, more), Ok(()));
        for less in [
            r#"{ "items": [] }"#,
            r#"{ "items": [{ "type": "drop" }, { "type": "add" }] }"#,
            r#"{ "meals": [] }"#,
            "{}",
            "not json",
        ] {
            assert_eq!(change(path, had, less), takes_away(path), "{less}");
        }
        let deleted = check_only_adds(&tool(&[(path, had)]), &tool(&[]), path);
        assert_eq!(deleted, takes_away(path));
    }

    #[test]
    fn agents_md_can_only_get_more_lines() {
        let path = "AGENTS.md";
        let had = "# Compra\n\nItems by day.\n";
        let more = "# Compra\n\nIt has functions/items.\n\nItems by day.\n";
        assert_eq!(change(path, had, more), Ok(()));
        assert_eq!(change(path, had, "# Compra\n"), takes_away(path));
        let deleted = check_only_adds(&tool(&[(path, had)]), &tool(&[]), path);
        assert_eq!(deleted, takes_away(path));
        // One that had none can get it.
        let written = check_only_adds(&tool(&[]), &tool(&[(path, more)]), path);
        assert_eq!(written, Ok(()));
    }

    #[test]
    fn a_function_can_be_new_and_nothing_else_changes() {
        let before = tool(&[("functions/items/index.js", "")]);
        let check = |path: &str| check_only_adds(&before, &before, path);
        assert_eq!(check("functions/meals/index.js"), Ok(()));
        let there = NotAnAddition::AlreadyHasFunction("items".to_string());
        assert_eq!(check("functions/items/other.js"), Err(there));
        for path in ["ui/index.html", "functions/items", "manifest.json"] {
            let out_of_reach = NotAnAddition::NotWritableInOtherTool(path.to_string());
            assert_eq!(check(path), Err(out_of_reach));
        }
    }
}
