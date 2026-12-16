use tool::{RulesHash, Tool};

use super::{
    Verdict,
    queries::{BuiltOn, StoredOp},
};

/// Finds the rules a received operation is validated under, before anything
/// else looks at it: the ones it names, once the tool's author has published
/// a version with them and this device's bundle carries them, as today's or
/// as earlier ones. It waits while no version with them has arrived, or
/// they are not in this device's bundle yet: it is newer than the bundle.
pub fn find(tool: &Tool, rules_oldest_first: &[RulesHash], stored: &StoredOp) -> Verdict {
    let named = stored.op.written.rules;
    if !rules_oldest_first.contains(&named) || tool.rules(&named).is_none() {
        return Verdict::Waiting;
    }
    Verdict::Ready
}

/// Refuses an operation written under earlier rules than its author's
/// previous one: tightened rules can't be got around by writing under the
/// old ones. Rules never come back once replaced, so the rules two
/// operations name say which was written after more rule changes. Called
/// once the operation's rules are found and the previous one is valid.
pub fn validate_after_previous(
    rules_oldest_first: &[RulesHash],
    stored: &StoredOp,
    previous: Option<&BuiltOn>,
) -> Verdict {
    let place = |rules: &RulesHash| {
        rules_oldest_first
            .iter()
            .position(|published| published == rules)
    };
    let after_later =
        previous.is_some_and(|previous| place(&previous.rules) > place(&stored.op.written.rules));
    if after_later {
        Verdict::Rejected
    } else {
        Verdict::Ready
    }
}

pub fn readable_under<'a>(
    rules_oldest_first: &'a [RulesHash],
    rules: &RulesHash,
) -> &'a [RulesHash] {
    match rules_oldest_first
        .iter()
        .position(|published| published == rules)
    {
        Some(place) => &rules_oldest_first[..=place],
        None => &[],
    }
}
