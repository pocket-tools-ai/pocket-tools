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

/// Refuses an operation that builds on one written after a later change of
/// the rules, its author's own previous one included: a rule never has to
/// read what later rules accepted, through `ctx.get` or `ctx.getLog`, and
/// tightened rules can't be got around by writing under the old ones. Rules
/// never come back once replaced, so the rules two operations name say which
/// was written after more rule changes. Called once the operation's rules
/// are found and everything it builds on is valid.
pub fn validate_dependencies(
    rules_oldest_first: &[RulesHash],
    stored: &StoredOp,
    built_on: &[&Option<BuiltOn>],
) -> Verdict {
    let place = |rules: RulesHash| {
        rules_oldest_first
            .iter()
            .position(|published| *published == rules)
    };
    let own = place(stored.op.written.rules);
    let builds_on_later = built_on
        .iter()
        .filter_map(|built_on| built_on.as_ref())
        .any(|built_on| place(built_on.rules) > own);
    if builds_on_later {
        Verdict::Rejected
    } else {
        Verdict::Ready
    }
}
