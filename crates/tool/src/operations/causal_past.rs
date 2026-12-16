use std::collections::BTreeMap;

use crate::Author;

// Every device must answer a rule's `ctx.get` and `ctx.getLog` alike, so a
// rule only sees what the author of the operation it validates had seen
// when writing it: what the operation builds on, what those build on, and
// so on, never whatever else a device happens to hold. An author's log of a
// topic is a line and each operation in it builds on the one before, so
// whoever has seen one has seen the log up to it: all an author had seen is
// one position per log, and whether an operation is in it is a comparison,
// however long the topic's history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CausalPast {
    furthest_seen: BTreeMap<Author, u64>,
}

impl CausalPast {
    pub fn holds(&self, author: &Author, seq: u64) -> bool {
        self.furthest_seen
            .get(author)
            .is_some_and(|furthest| seq <= *furthest)
    }

    /// What whoever builds on the operation at `seq` of `author`'s log sees
    /// through it, when `self` is what its author had seen: that and the
    /// operation itself.
    pub fn with(mut self, author: Author, seq: u64) -> Self {
        self.extend([(author, seq)]);
        self
    }

    pub fn furthest_seen(&self) -> impl Iterator<Item = (Author, u64)> + '_ {
        self.furthest_seen
            .iter()
            .map(|(author, furthest)| (*author, *furthest))
    }
}

// Whoever builds on several operations has seen whatever any of them had:
// in each log, as far as the one that had seen furthest.
impl Extend<(Author, u64)> for CausalPast {
    fn extend<Seen: IntoIterator<Item = (Author, u64)>>(&mut self, seen: Seen) {
        for (author, seq) in seen {
            let furthest = self.furthest_seen.entry(author).or_insert(seq);
            *furthest = seq.max(*furthest);
        }
    }
}

impl FromIterator<(Author, u64)> for CausalPast {
    fn from_iter<Seen: IntoIterator<Item = (Author, u64)>>(seen: Seen) -> Self {
        let mut past = CausalPast::default();
        past.extend(seen);
        past
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marta() -> Author {
        Author::stand_in("marta")
    }

    fn joan() -> Author {
        Author::stand_in("joan")
    }

    #[test]
    fn nothing_is_in_the_past_of_an_operation_that_builds_on_nothing() {
        assert!(!CausalPast::default().holds(&marta(), 0));
    }

    #[test]
    fn a_log_is_seen_up_to_the_furthest_operation_seen_of_it() {
        let past = CausalPast::default().with(marta(), 2);
        assert!(past.holds(&marta(), 0));
        assert!(past.holds(&marta(), 2));
        assert!(!past.holds(&marta(), 3));
        assert!(!past.holds(&joan(), 0));
    }

    #[test]
    fn building_on_several_operations_sees_what_any_of_them_had() {
        let through_marta = CausalPast::default().with(marta(), 4).with(joan(), 1);
        let through_joan = CausalPast::default().with(marta(), 2).with(joan(), 3);
        let both: CausalPast = through_marta
            .furthest_seen()
            .chain(through_joan.furthest_seen())
            .collect();
        assert_eq!(both, CausalPast::default().with(marta(), 4).with(joan(), 3));
    }
}
