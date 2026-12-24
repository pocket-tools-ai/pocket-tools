//! A tool's versions are a graph, as Git's commits are: each names the ones
//! it was made from, its parents. So nothing else has to say what a version
//! was made on, what it takes in, or what two of them have in common.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use tool::{BundleHash, RulesHash, VersionHash};

pub const MAX_PARENTS: usize = 2;

/// The tool at one point: its files, and the versions it was made from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub bundle: BundleHash,
    /// As whoever made it says: checked against the bundle before it runs.
    pub rules: RulesHash,
    pub parents: Vec<VersionHash>,
}

impl Version {
    /// The same whoever publishes it, unlike the hash of the operation that
    /// carries it.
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

#[derive(Clone, Debug, Default)]
pub struct VersionGraph(HashMap<VersionHash, Version>);

impl VersionGraph {
    pub fn get(&self, hash: &VersionHash) -> Option<&Version> {
        self.0.get(hash)
    }

    pub fn self_and_ancestors(&self, version: VersionHash) -> HashSet<VersionHash> {
        let mut visited = HashSet::new();
        let mut to_visit = vec![version];
        while let Some(hash) = to_visit.pop() {
            if let Some(version) = self.get(&hash)
                && visited.insert(hash)
            {
                to_visit.extend(&version.parents);
            }
        }
        visited
    }

    pub fn last_common_ancestor(&self, one: VersionHash, other: VersionHash) -> Option<&Version> {
        let ancestors_of_other = self.self_and_ancestors(other);
        self.nearest_ancestor_where(one, |hash| ancestors_of_other.contains(hash))
    }

    /// If a version matches, so must every ancestor of it: the search stops at
    /// the first that does. Branches merged into each other crosswise can
    /// leave several, equally near: every device then picks the same one.
    pub fn nearest_ancestor_where(
        &self,
        version: VersionHash,
        matches: impl Fn(&VersionHash) -> bool,
    ) -> Option<&Version> {
        let mut visited = HashSet::new();
        let mut candidates = Vec::new();
        let mut to_visit = vec![version];
        while let Some(hash) = to_visit.pop() {
            if !visited.insert(hash) {
                continue;
            }
            if matches(&hash) {
                candidates.push(hash);
            } else if let Some(version) = self.get(&hash) {
                to_visit.extend(&version.parents);
            }
        }
        self.without_ancestors_of_each_other(candidates)
            .into_iter()
            .max()
            .and_then(|hash| self.get(&hash))
    }

    fn without_ancestors_of_each_other(&self, versions: Vec<VersionHash>) -> Vec<VersionHash> {
        if versions.len() < 2 {
            return versions;
        }
        let ancestors_of_each: Vec<HashSet<VersionHash>> = versions
            .iter()
            .map(|version| {
                let mut ancestors = self.self_and_ancestors(*version);
                ancestors.remove(version);
                ancestors
            })
            .collect();
        let is_ancestor_of_another = |version: &VersionHash| {
            ancestors_of_each
                .iter()
                .any(|ancestors| ancestors.contains(version))
        };
        versions
            .into_iter()
            .filter(|version| !is_ancestor_of_another(version))
            .collect()
    }

    /// The version and its ancestors, but for those `already_present`, which
    /// must come with all of their own.
    pub fn missing_history_oldest_first(
        &self,
        version: VersionHash,
        already_present: impl Fn(&VersionHash) -> bool,
    ) -> Vec<Version> {
        enum Step {
            VisitParents(VersionHash),
            AddAfterParents(VersionHash),
        }
        let mut visited = HashSet::new();
        let mut oldest_first = Vec::new();
        let mut steps = vec![Step::VisitParents(version)];
        while let Some(step) = steps.pop() {
            match step {
                Step::VisitParents(hash) => {
                    if already_present(&hash) || !visited.insert(hash) {
                        continue;
                    }
                    steps.push(Step::AddAfterParents(hash));
                    let parents = self.get(&hash).map(|version| &version.parents);
                    let parents = parents.into_iter().flatten();
                    steps.extend(parents.map(|parent| Step::VisitParents(*parent)));
                }
                Step::AddAfterParents(hash) => oldest_first.extend(self.get(&hash).cloned()),
            }
        }
        oldest_first
    }
}

pub struct BranchHistory<'a> {
    graph: &'a VersionGraph,
    /// For each version in the branch, which of its heads brought it in.
    head_index_by_version: HashMap<VersionHash, usize>,
}

impl<'a> BranchHistory<'a> {
    pub fn new(graph: &'a VersionGraph, heads_oldest_first: &[Version]) -> Self {
        let mut head_index_by_version = HashMap::new();
        for (head_index, head) in heads_oldest_first.iter().enumerate() {
            let brought_in = graph.missing_history_oldest_first(head.hash(), |version| {
                head_index_by_version.contains_key(version)
            });
            for version in brought_in {
                head_index_by_version.insert(version.hash(), head_index);
            }
        }
        BranchHistory {
            graph,
            head_index_by_version,
        }
    }

    pub fn contains(&self, version: &VersionHash) -> bool {
        self.head_index_by_version.contains_key(version)
    }

    /// The answer never changes, whatever the branch merges later.
    pub fn first_head_is_ancestor_of(&self, version: VersionHash) -> bool {
        let is_first_head = |hash: &VersionHash| self.head_index_by_version.get(hash) == Some(&0);
        let nearest = self.graph.nearest_ancestor_where(version, is_first_head);
        nearest.is_some_and(|first_head| first_head.hash() != version)
    }

    /// For a version already merged, the one from before it was.
    pub fn merge_base(&self, version: VersionHash) -> Option<&'a Version> {
        let merged_in_head = self.head_index_by_version.get(&version);
        let in_branch_before_merge = |hash: &VersionHash| {
            let head_index = self.head_index_by_version.get(hash);
            match (head_index, merged_in_head) {
                (Some(head_index), Some(merged_in_head)) => head_index < merged_in_head,
                (Some(_), None) => true,
                (None, _) => false,
            }
        };
        self.graph
            .nearest_ancestor_where(version, in_branch_before_merge)
    }
}

impl FromIterator<Version> for VersionGraph {
    fn from_iter<T: IntoIterator<Item = Version>>(versions: T) -> Self {
        VersionGraph(
            versions
                .into_iter()
                .map(|version| (version.hash(), version))
                .collect(),
        )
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
                graph.last_common_ancestor(x.hash(), y.hash()),
                graph.last_common_ancestor(y.hash(), x.hash())
            );
            graph.last_common_ancestor(x.hash(), y.hash()).cloned()
        };

        assert_eq!(common(&b, &two), Some(one.clone()));
        // Once taken in, what comes after goes on from there.
        assert_eq!(common(&c, &four), Some(b.clone()));
        // One that comes from the other is what they have in common.
        assert_eq!(common(&two, &four), Some(two.clone()));
        assert_eq!(common(&two, &two), Some(two.clone()));
        assert_eq!(common(&version("elsewhere", &[]), &two), None);

        // A branch that took `main` in, and went on: the last of the two it
        // comes from.
        let caught_up = version("caught up", &[&b, &two]);
        let graph: VersionGraph = [&one, &two, &a, &b, &three, &caught_up]
            .into_iter()
            .cloned()
            .collect();
        let with_two = graph.last_common_ancestor(caught_up.hash(), two.hash());
        assert_eq!(with_two, Some(&two));

        let main = BranchHistory::new(&graph, &[one.clone(), two.clone(), three.clone()]);
        // Before the branch took it in, and what goes on from it since.
        assert_eq!(main.merge_base(b.hash()), Some(&one));
        assert!(main.contains(&a.hash()) && !main.contains(&caught_up.hash()));
        assert!(
            main.first_head_is_ancestor_of(two.hash())
                && !main.first_head_is_ancestor_of(one.hash())
        );

        let missing = graph.missing_history_oldest_first(three.hash(), |hash| *hash == one.hash());
        assert_eq!(missing.len(), 4);
        assert_eq!(missing.last(), Some(&three));
        let place = |version: &Version| missing.iter().position(|one| one == version);
        assert!(place(&a) < place(&b));

        let ancestors = graph.self_and_ancestors(three.hash());
        assert_eq!(ancestors.len(), 5);
        assert!(ancestors.contains(&a.hash()) && !ancestors.contains(&c.hash()));
    }
}
