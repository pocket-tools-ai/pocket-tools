use std::collections::{BTreeMap, BTreeSet};

use super::Translation;
use crate::{Problem, ProblemKind, bundle::layout};

const CALL: &str = "translate(";

/// Only of those written out in the call: `translate('add_song')`.
pub(super) fn unknown_messages(
    files: &BTreeMap<String, Vec<u8>>,
    original: &Translation,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (path, source) in files.iter().filter(|(path, _)| layout::is_code(path)) {
        let source = String::from_utf8_lossy(source);
        let unknown: BTreeSet<&str> = keys_in_calls(&source)
            .filter(|key| !original.messages.contains_key(*key))
            .collect();
        problems.extend(
            unknown
                .into_iter()
                .map(|key| Problem::new(path, ProblemKind::UnknownMessage(key.to_string()))),
        );
    }
    problems
}

fn keys_in_calls(source: &str) -> impl Iterator<Item = &str> {
    source.match_indices(CALL).filter_map(|(at, _)| {
        // CSS has a `translate(` too, in texts: `"translate(" + x`.
        let is_in_a_text = source[..at].ends_with(['"', '\'', '`', '-']);
        let argument = source[at + CALL.len()..].trim_start();
        let quote = argument
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))?;
        let (key, _) = argument[1..].split_once(quote)?;
        let is_a_key = !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
        (is_a_key && !is_in_a_text).then_some(key)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_written_in_a_call_are_found() {
        let source = r#"
            title: translate('add_song'), ctx.translate( "songs", { count }),
            translate(key), translate(`by_${kind}`),
            "translate(" + x + "px)", 'rotate(3) translate("+x+")',
        "#;
        let keys: Vec<&str> = keys_in_calls(source).collect();
        assert_eq!(keys, ["add_song", "songs"]);
    }
}
