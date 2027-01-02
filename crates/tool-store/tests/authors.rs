//! Versions of a tool that several people are the authors of.

mod fixtures;

use std::sync::Arc;

use tool::{Author, BlobHash, BundleHash, OpHash, RulesHash, Tool, VersionHash, testing::TestTool};
use tool_store::{
    Branch, Database, Profile, ReceivedVersionOp, RequestState, ToolStore, Version, VersionOp,
};

const MARTA: &str = "marta";
const JOAN: &str = "joan";

fn tool() -> Arc<Tool> {
    let bundle = TestTool::new().open_topic("items").bundle();
    Arc::new(bundle.made_by_fictional_author(MARTA).compile().unwrap())
}

fn store() -> ToolStore {
    ToolStore::new(tool(), Database::open_in_memory().unwrap()).unwrap()
}

fn version(look: &str, rules: RulesHash, parents: &[&Version]) -> Version {
    Version {
        bundle: BundleHash::of(look.as_bytes()),
        rules,
        parents: parents.iter().map(|parent| parent.hash()).collect(),
    }
}

fn first() -> Version {
    version("first", tool().rules_hash(), &[])
}

fn look(look: &str, parents: &[&Version]) -> Version {
    version(look, tool().rules_hash(), parents)
}

/// One person's log in the versions topic, as it is signed.
struct Log {
    author: &'static str,
    ops: Vec<ReceivedVersionOp>,
}

impl Log {
    fn of(author: &'static str) -> Self {
        Log {
            author,
            ops: Vec::new(),
        }
    }

    fn sign(mut self, op: VersionOp) -> Self {
        let seq = self.ops.len() as u64;
        self.ops.push(ReceivedVersionOp {
            hash: OpHash::of(format!("{}-{seq}", self.author).as_bytes()),
            author: Author::fictional(self.author),
            seq,
            timestamp: seq,
            is_by_an_author: true,
            op,
        });
        self
    }

    fn versions(self, versions: &[&Version]) -> Self {
        let sign = |log: Self, version: &&Version| log.sign(VersionOp::Version((*version).clone()));
        versions.iter().fold(self, sign)
    }

    fn publish(self, version: &Version, takes_place_of: &[&Version]) -> Self {
        self.sign(VersionOp::SetBranchHead {
            branch: Branch::Main,
            version: version.hash(),
            takes_place_of: takes_place_of.iter().map(|one| one.hash()).collect(),
            seen_author_changes: Vec::new(),
        })
    }
}

fn receive(store: &ToolStore, logs: &[&Log]) {
    for op in logs.iter().flat_map(|log| &log.ops) {
        store.receive_version(op).unwrap();
    }
}

fn newest(store: &ToolStore) -> Vec<VersionHash> {
    let main = store.versions.main_history().unwrap();
    let mut newest: Vec<VersionHash> = main
        .newest()
        .into_iter()
        .map(|one| one.version.hash())
        .collect();
    newest.sort();
    newest
}

fn hashes(versions: &[&Version]) -> Vec<VersionHash> {
    let mut hashes: Vec<VersionHash> = versions.iter().map(|version| version.hash()).collect();
    hashes.sort();
    hashes
}

/// What a device that runs `running` moves to.
fn moves_to(store: &ToolStore, running: &Version) -> Option<VersionHash> {
    let main = store.versions.main_history().unwrap();
    main.newest_from(running.bundle)
        .map(|newest| newest.version.hash())
}

#[test]
fn one_author_goes_on_from_where_another_left_it() {
    let (one, two) = (first(), look("two", &[&first()]));
    let three = look("three", &[&two]);
    let martas = Log::of(MARTA)
        .versions(&[&one])
        .publish(&one, &[])
        .versions(&[&two, &three])
        .publish(&three, &[&two]);
    let joans = Log::of(JOAN).versions(&[&one, &two]).publish(&two, &[&one]);

    for logs in [[&martas, &joans], [&joans, &martas]] {
        let store = store();
        receive(&store, &logs);
        let published = store.versions.published().unwrap();
        assert_eq!(published, [one.clone(), two.clone(), three.clone()]);
        assert_eq!(newest(&store), hashes(&[&three]));
        assert_eq!(moves_to(&store, &one), Some(three.hash()));
        assert_eq!(moves_to(&store, &three), None);
    }
}

#[test]
fn of_two_published_at_once_a_device_keeps_the_one_it_has_until_they_are_merged() {
    let one = first();
    let (martas_two, joans_two) = (look("marta's", &[&one]), look("joan's", &[&one]));
    let both = look("both", &[&martas_two, &joans_two]);
    let martas = Log::of(MARTA)
        .versions(&[&one])
        .publish(&one, &[])
        .versions(&[&martas_two])
        .publish(&martas_two, &[]);
    let joans = Log::of(JOAN)
        .versions(&[&one, &joans_two])
        .publish(&joans_two, &[&one]);
    let store = store();

    receive(&store, &[&martas, &joans]);
    assert_eq!(newest(&store), hashes(&[&martas_two, &joans_two]));
    assert_eq!(moves_to(&store, &martas_two), None);
    assert_eq!(moves_to(&store, &joans_two), None);
    assert_eq!(
        moves_to(&store, &one),
        Some(martas_two.hash()),
        "the one that arrived first"
    );

    let merging = joans
        .versions(&[&martas_two, &both])
        .publish(&both, &[&martas_two]);
    receive(&store, &[&merging]);
    assert_eq!(newest(&store), hashes(&[&both]));
    for running in [&one, &martas_two, &joans_two] {
        assert_eq!(moves_to(&store, running), Some(both.hash()));
    }
}

#[test]
fn two_who_merge_alike_publish_the_same_version() {
    let one = first();
    let (martas_two, joans_two) = (look("marta's", &[&one]), look("joan's", &[&one]));
    let both = look("both", &[&martas_two, &joans_two]);
    let martas = Log::of(MARTA)
        .versions(&[&one])
        .publish(&one, &[])
        .versions(&[&martas_two])
        .publish(&martas_two, &[])
        .versions(&[&joans_two, &both])
        .publish(&both, &[&joans_two]);
    let joans = Log::of(JOAN)
        .versions(&[&one, &joans_two])
        .publish(&joans_two, &[&one])
        .versions(&[&martas_two, &both])
        .publish(&both, &[&martas_two]);
    let store = store();
    receive(&store, &[&martas, &joans]);
    assert_eq!(newest(&store), hashes(&[&both]));
    assert_eq!(store.versions.published().unwrap().len(), 4);
}

#[test]
fn a_version_must_come_from_those_whose_place_it_takes() {
    let one = first();
    let (two, elsewhere) = (look("two", &[&one]), look("elsewhere", &[&one]));
    let martas = Log::of(MARTA)
        .versions(&[&one])
        .publish(&one, &[])
        .versions(&[&two])
        .publish(&two, &[]);
    let leaves_two_behind = Log::of(JOAN)
        .versions(&[&one, &elsewhere])
        .publish(&elsewhere, &[&two]);
    let begins_apart = Log::of("pere").versions(&[&one]).publish(&one, &[]);
    let store = store();
    receive(&store, &[&martas, &leaves_two_behind, &begins_apart]);
    assert_eq!(newest(&store), hashes(&[&two]));
}

#[test]
fn rules_changed_at_once_come_neither_before_the_other() {
    let one = first();
    let (stricter, looser) = (RulesHash::of(b"stricter"), RulesHash::of(b"looser"));
    let martas_two = version("marta's", stricter, &[&one]);
    let joans_two = version("joan's", looser, &[&one]);
    let merged_rules = RulesHash::of(b"merged");
    let both = version("both", merged_rules, &[&martas_two, &joans_two]);
    let back = version("back", one.rules, &[&both]);
    let martas = Log::of(MARTA)
        .versions(&[&one])
        .publish(&one, &[])
        .versions(&[&martas_two])
        .publish(&martas_two, &[]);
    let joans = Log::of(JOAN)
        .versions(&[&one, &joans_two])
        .publish(&joans_two, &[&one])
        .versions(&[&martas_two, &both])
        .publish(&both, &[&martas_two])
        .versions(&[&back])
        .publish(&back, &[]);
    let store = store();
    receive(&store, &[&martas, &joans]);

    assert_eq!(
        newest(&store),
        hashes(&[&both]),
        "the first rules can't return"
    );
    let rules = store.versions.main_history().unwrap().rules();
    assert!(rules.is_same_or_earlier(&one.rules, &stricter));
    assert!(!rules.is_same_or_earlier(&stricter, &looser));
    assert!(!rules.is_same_or_earlier(&looser, &stricter));
    for earlier in [one.rules, stricter, looser, merged_rules] {
        assert!(rules.is_same_or_earlier(&earlier, &merged_rules));
    }
}

#[test]
fn the_tools_maker_alone_starts_the_group_of_its_authors() {
    let store = store();
    let creation = OpHash::of(b"the group");
    let start = |creation| VersionOp::StartAuthorsGroup { creation };
    receive(
        &store,
        &[&Log::of(JOAN).sign(start(OpHash::of(b"another")))],
    );
    assert_eq!(store.versions.authors_group().unwrap(), None);
    let martas = Log::of(MARTA)
        .sign(start(creation))
        .sign(start(OpHash::of(b"a second")));
    receive(&store, &[&martas]);
    assert_eq!(store.versions.authors_group().unwrap(), Some(creation));

    let (marta, joan) = (Author::fictional(MARTA), Author::fictional(JOAN));
    assert_eq!(store.versions.tool_authors().unwrap(), [marta]);
    store.set_tool_authors(&[marta, joan]).unwrap();
    assert_eq!(store.versions.tool_authors().unwrap().len(), 2);
}

#[test]
fn people_are_known_by_the_name_and_picture_they_last_gave() {
    let store = store();
    let profile = |name: &str, picture: Option<&str>| Profile {
        name: name.to_string(),
        avatar: picture.map(|picture| BlobHash::of(picture.as_bytes())),
    };
    let joans = Log::of(JOAN).sign(VersionOp::AskToBeAuthor(profile("Joan", Some("his"))));
    let request = joans.ops[0].hash;
    receive(&store, &[&joans]);
    let asked = store.versions.author_requests().unwrap();
    assert_eq!((asked.len(), &*asked[0].profile.name), (1, "Joan"));
    assert!(!asked[0].is_declined);

    let martas = Log::of(MARTA)
        .sign(VersionOp::AuthorProfile(profile("Marta", None)))
        .sign(VersionOp::AuthorProfile(profile("Marta", Some("hers"))))
        .sign(VersionOp::DeclineAuthor {
            request,
            seen_author_changes: Vec::new(),
        });
    receive(&store, &[&martas]);
    assert!(store.versions.author_requests().unwrap()[0].is_declined);
    let (marta, joan) = (Author::fictional(MARTA), Author::fictional(JOAN));
    let profiles = store.versions.profiles().unwrap();
    assert_eq!(profiles[&marta], profile("Marta", Some("hers")));
    assert_eq!(profiles[&joan], profile("Joan", Some("his")));
    // His was declined, and nobody else shows it.
    let hers = (BlobHash::of(b"hers"), marta);
    let needed = store.versions.list_needed_avatars(&marta).unwrap();
    assert_eq!(needed, [hers]);
}

#[test]
fn two_authors_may_answer_a_request_at_once() {
    let one = first();
    let peres = look("pere's", &[&one]);
    let asking = Log::of("pere")
        .versions(&[&peres])
        .sign(VersionOp::ChangeRequest {
            version: peres.hash(),
            title: String::new(),
            summary: String::new(),
        });
    let decline = VersionOp::Decline {
        change_request: asking.ops[1].hash,
        seen_author_changes: Vec::new(),
    };
    let martas = Log::of(MARTA)
        .versions(&[&one])
        .publish(&one, &[])
        .sign(decline.clone());
    let joans = Log::of(JOAN).sign(decline).versions(&[&one]);
    let two = look("two", &[&one]);
    let joans = joans.versions(&[&two]).publish(&two, &[&one]);
    let store = store();
    receive(&store, &[&martas, &asking, &joans]);
    let requests = store.versions.change_requests().unwrap();
    assert_eq!(requests[0].state, RequestState::Declined);
    assert_eq!(newest(&store), hashes(&[&two]), "Joan's log goes on");
}
