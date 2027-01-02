//! What `main` has been at. Its authors publish each on their own device, so two
//! may publish at once: then `main` has two newest versions until one of them
//! publishes another that takes the place of both.

use std::collections::{BTreeSet, HashMap, HashSet};

use tool::{Author, BundleHash, RulesHash, VersionHash};

use super::Version;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedVersion {
    pub version: Version,
    pub published_by: Author,
    /// Those that were the newest for whoever published it.
    pub takes_place_of: BTreeSet<VersionHash>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainHistory {
    /// Each after those it takes the place of, and otherwise as they arrived.
    published: Vec<PublishedVersion>,
}

impl MainHistory {
    /// One that two authors published is one version.
    pub fn from_arrived(arrived: Vec<PublishedVersion>) -> Self {
        let mut waiting: Vec<PublishedVersion> = Vec::new();
        for one in arrived {
            let hash = one.version.hash();
            match waiting
                .iter_mut()
                .find(|other| other.version.hash() == hash)
            {
                Some(same) => same.takes_place_of.extend(one.takes_place_of),
                None => waiting.push(one),
            }
        }
        let mut placed = HashSet::new();
        let mut published = Vec::new();
        while let Some(next) = waiting.iter().position(|one| {
            one.takes_place_of
                .iter()
                .all(|before| placed.contains(before))
        }) {
            let one = waiting.remove(next);
            placed.insert(one.version.hash());
            published.push(one);
        }
        MainHistory { published }
    }

    pub fn is_empty(&self) -> bool {
        self.published.is_empty()
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &PublishedVersion> {
        self.published.iter()
    }

    pub fn versions(&self) -> Vec<Version> {
        self.iter().map(|one| one.version.clone()).collect()
    }

    fn get(&self, hash: &VersionHash) -> Option<&PublishedVersion> {
        self.iter().find(|one| one.version.hash() == *hash)
    }

    pub fn contains(&self, hash: &VersionHash) -> bool {
        self.get(hash).is_some()
    }

    /// More than one while its authors have some to merge.
    pub fn newest(&self) -> Vec<&PublishedVersion> {
        let replaced: HashSet<&VersionHash> =
            self.iter().flat_map(|one| &one.takes_place_of).collect();
        self.iter()
            .filter(|one| !replaced.contains(&one.version.hash()))
            .collect()
    }

    pub fn before(&self, version: &VersionHash) -> HashSet<VersionHash> {
        let mut before = HashSet::new();
        let mut to_visit = vec![*version];
        while let Some(hash) = to_visit.pop() {
            for earlier in self
                .get(&hash)
                .into_iter()
                .flat_map(|one| &one.takes_place_of)
            {
                if before.insert(*earlier) {
                    to_visit.push(*earlier);
                }
            }
        }
        before
    }

    /// Of those that come from the one whose bundle a device runs, the newest. Of
    /// several, which arrived first: the others wait to be merged. None if it runs
    /// the newest already, or one nobody published.
    pub fn newest_from(&self, running: BundleHash) -> Option<&PublishedVersion> {
        let running = self.iter().rfind(|one| one.version.bundle == running)?;
        let running = running.version.hash();
        self.newest()
            .into_iter()
            .find(|newest| self.before(&newest.version.hash()).contains(&running))
    }

    pub fn rules(&self) -> RulesHistory {
        let mut up_to: HashMap<RulesHash, HashSet<RulesHash>> = HashMap::new();
        let mut oldest_first = Vec::new();
        for one in &self.published {
            let rules = one.version.rules;
            if !oldest_first.contains(&rules) {
                oldest_first.push(rules);
            }
            let earlier = self.before(&one.version.hash());
            let earlier = earlier.iter().filter_map(|hash| self.get(hash));
            let up_to = up_to.entry(rules).or_default();
            up_to.extend(earlier.map(|earlier| earlier.version.rules));
            up_to.insert(rules);
        }
        RulesHistory {
            oldest_first,
            up_to,
        }
    }

    /// Whether the rules of a version that takes the place of these were the
    /// tool's before, and others took their place.
    pub(crate) fn had_replaced(
        &self,
        rules: RulesHash,
        takes_place_of: &BTreeSet<VersionHash>,
    ) -> bool {
        let has_these = |hash: &VersionHash| {
            let version = self.get(hash).map(|one| &one.version);
            version.is_some_and(|version| version.rules == rules)
        };
        let mut all_before: HashSet<VersionHash> = takes_place_of.iter().copied().collect();
        for version in takes_place_of {
            all_before.extend(self.before(version));
        }
        all_before
            .iter()
            .filter(|version| !has_these(version))
            .any(|with_others| self.before(with_others).iter().any(has_these))
    }
}

/// Which rules came before which. Of two that took the place of the same ones at
/// once, neither did.
#[derive(Clone, Debug, Default)]
pub struct RulesHistory {
    pub oldest_first: Vec<RulesHash>,
    up_to: HashMap<RulesHash, HashSet<RulesHash>>,
}

impl RulesHistory {
    pub fn contains(&self, rules: &RulesHash) -> bool {
        self.up_to.contains_key(rules)
    }

    pub fn is_same_or_earlier(&self, one: &RulesHash, than: &RulesHash) -> bool {
        self.up_to
            .get(than)
            .is_some_and(|up_to| up_to.contains(one))
    }
}
