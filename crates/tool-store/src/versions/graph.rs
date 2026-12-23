//! A tool's versions are a graph, as Git's commits are: each names the ones
//! it was made from, its parents. So nothing else has to say what a version
//! was made on, what it takes in, or what two of them have in common.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use tool::{BundleHash, RulesHash, VersionHash};

/// The tool at one point: its files, and the versions it was made from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub bundle: BundleHash,
    /// As whoever made it says: checked against the bundle before it runs.
    pub rules: RulesHash,
    /// None for the version a tool begins with, and several for one that
    /// puts others together.
    pub parents: Vec<VersionHash>,
}

impl Version {
    /// What it is known by: the same version has the same hash whoever made
    /// it and wherever it is kept.
    pub fn hash(&self) -> VersionHash {
        // Every part has the same length, so no two versions write the same.
        let mut bytes = Vec::with_capacity(32 * (2 + self.parents.len()));
        bytes.extend(self.bundle.as_bytes());
        bytes.extend(self.rules.as_bytes());
        for parent in &self.parents {
            bytes.extend(parent.as_bytes());
        }
        VersionHash::of(&bytes)
    }
}

/// Versions, and how they come from each other.
#[derive(Clone, Debug, Default)]
pub struct VersionGraph(HashMap<VersionHash, Version>);

impl VersionGraph {
    pub fn get(&self, hash: &VersionHash) -> Option<&Version> {
        self.0.get(hash)
    }

    pub fn contains(&self, hash: &VersionHash) -> bool {
        self.0.contains_key(hash)
    }

    /// The version itself and every one it comes from.
    pub fn history(&self, of: VersionHash) -> HashSet<VersionHash> {
        let mut history = HashSet::new();
        let mut to_visit = vec![of];
        while let Some(hash) = to_visit.pop() {
            if let Some(version) = self.get(&hash)
                && history.insert(hash)
            {
                to_visit.extend(&version.parents);
            }
        }
        history
    }

    /// The last version two of them have in common, which is what each side
    /// changed from: in both histories, and in that of no other that is.
    /// Two sides that took each other in crosswise may have several: every
    /// device then takes the same one.
    pub fn last_in_common(&self, one: VersionHash, other: VersionHash) -> Option<&Version> {
        let others = self.history(other);
        let in_common: HashSet<VersionHash> = self
            .history(one)
            .into_iter()
            .filter(|hash| others.contains(hash))
            .collect();
        let has_a_later_one: HashSet<VersionHash> = in_common
            .iter()
            .filter_map(|hash| self.get(hash))
            .flat_map(|version| &version.parents)
            .copied()
            .collect();
        in_common
            .difference(&has_a_later_one)
            .max()
            .and_then(|hash| self.get(hash))
    }
}

impl Extend<Version> for VersionGraph {
    fn extend<T: IntoIterator<Item = Version>>(&mut self, versions: T) {
        self.0.extend(
            versions
                .into_iter()
                .map(|version| (version.hash(), version)),
        );
    }
}

impl FromIterator<Version> for VersionGraph {
    fn from_iter<T: IntoIterator<Item = Version>>(versions: T) -> Self {
        let mut graph = VersionGraph::default();
        graph.extend(versions);
        graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(name: &str, parents: &[&Version]) -> Version {
        Version {
            bundle: BundleHash::of(name.as_bytes()),
            rules: RulesHash::of(b"rules"),
            parents: parents.iter().map(|parent| parent.hash()).collect(),
        }
    }

    #[test]
    fn a_version_is_known_by_what_it_is_and_where_it_comes_from() {
        let first = version("1", &[]);
        assert_eq!(first.hash(), version("1", &[]).hash());
        assert_ne!(first.hash(), version("2", &[]).hash());
        // The same files made from another version are another version.
        let second = version("2", &[&first]);
        assert_ne!(version("1", &[&second]).hash(), first.hash());
    }

    /// ```text
    /// 1 -- 2 -------- 3 -- 4
    ///  \- a -- b --/ \- c
    /// ```
    #[test]
    fn two_versions_have_in_common_the_last_both_come_from() {
        let one = version("1", &[]);
        let two = version("2", &[&one]);
        let a = version("a", &[&one]);
        let b = version("b", &[&a]);
        let three = version("3", &[&two, &b]);
        let four = version("4", &[&three]);
        let c = version("c", &[&b]);
        let graph: VersionGraph = [&one, &two, &a, &b, &three, &four, &c]
            .into_iter()
            .cloned()
            .collect();
        let common = |x: &Version, y: &Version| {
            assert_eq!(
                graph.last_in_common(x.hash(), y.hash()),
                graph.last_in_common(y.hash(), x.hash())
            );
            graph.last_in_common(x.hash(), y.hash()).cloned()
        };

        assert_eq!(common(&b, &two), Some(one.clone()));
        // Once taken in, what comes after goes on from there.
        assert_eq!(common(&c, &four), Some(b.clone()));
        // One that comes from the other is what they have in common.
        assert_eq!(common(&two, &four), Some(two.clone()));
        assert_eq!(common(&two, &two), Some(two.clone()));
        assert_eq!(common(&version("elsewhere", &[]), &two), None);

        let history = graph.history(three.hash());
        assert_eq!(history.len(), 5);
        assert!(history.contains(&a.hash()) && !history.contains(&c.hash()));
    }
}
