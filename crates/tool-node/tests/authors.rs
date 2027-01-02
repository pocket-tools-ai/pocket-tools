mod fixtures;

use std::{path::Path, time::Duration};

use fixtures::{key_of, open_list, open_list_through, until_writable};
use tool::{Author, OpHash, ToolBundle};
use tool_node::{
    Credentials, NewestVersionCheck, Person, ToolNode, ToolNodeError, VersionRefusal,
    testing::{MemRelay, until},
};

const PATIENCE: Duration = Duration::from_secs(30);

fn with_file(node: &ToolNode, path: &str, contents: &str) -> ToolBundle {
    let mut files = node.tool().bundle().files().clone();
    files.insert(path.to_string(), contents.as_bytes().to_vec());
    ToolBundle::new(files).unwrap()
}

fn goes_by(name: &str) -> Person {
    Person {
        name: name.to_string(),
        avatar_jpeg: None,
    }
}

fn refusal<T: std::fmt::Debug>(refused: Result<T, ToolNodeError>) -> VersionRefusal {
    match refused {
        Err(ToolNodeError::Version(refusal)) => refusal,
        other => panic!("it was not refused: {other:?}"),
    }
}

/// Marta made the tool.
struct MartaAndJoan {
    relay: MemRelay,
    martas: Credentials,
    joans: Credentials,
    marta: ToolNode,
    joan: ToolNode,
}

impl MartaAndJoan {
    async fn open(dir: &Path) -> Self {
        let relay = MemRelay::default();
        let (martas, joans) = (Credentials::generate(), Credentials::generate());
        let marta = open_through(&relay, dir, "marta", &martas, &martas).await;
        let joan = open_through(&relay, dir, "joan", &joans, &martas).await;
        until_writable(&joan).await;
        MartaAndJoan {
            relay,
            martas,
            joans,
            marta,
            joan,
        }
    }

    async fn open_with_both_authors(dir: &Path) -> Self {
        let both = Box::pin(Self::open(dir)).await;
        let request = ask(&both.joan, &both.marta, "Joan").await;
        both.marta
            .versions()
            .accept_author(request, goes_by("Marta"))
            .await
            .unwrap();
        until_authors(&both.joan, 2).await;
        both
    }

    async fn close(self) {
        self.marta.close().await;
        self.joan.close().await;
    }
}

async fn open_through(
    relay: &MemRelay,
    dir: &Path,
    who: &str,
    credentials: &Credentials,
    maker: &Credentials,
) -> ToolNode {
    let dir = dir.join(who);
    std::fs::create_dir_all(&dir).unwrap();
    open_list_through(&dir, credentials, maker, Some(relay.relays())).await
}

async fn ask(from: &ToolNode, to: &ToolNode, name: &str) -> OpHash {
    let asking = from.versions().ask_to_be_author(goes_by(name));
    asking.await.unwrap();
    until("the request reaches an author", async || {
        let requests = to.versions().list_author_requests().await.unwrap();
        let request = requests.into_iter().find(|request| request.name == name);
        request.map(|request| request.hash)
    })
    .await
}

async fn until_authors(node: &ToolNode, count: usize) {
    until("everyone knows who the authors are", async || {
        (node.versions().list_authors().await.unwrap().len() == count).then_some(())
    })
    .await;
}

/// More may be there already: on one computer, devices reach each other without the relay.
async fn until_main_has(node: &ToolNode, count: usize) {
    until("the versions arrive", async || {
        (node.versions().list_versions().unwrap().len() >= count).then_some(())
    })
    .await;
}

async fn newest_from_its_own(node: &ToolNode) -> NewestVersionCheck {
    let running = node.tool().bundle().hash();
    until("the version's files arrive", async || {
        let checked = node.versions().check_newest_version(running).await.unwrap();
        (checked != NewestVersionCheck::BundleNotArrivedYet).then_some(checked)
    })
    .await
}

fn style_of(checked: &NewestVersionCheck) -> &[u8] {
    match checked {
        NewestVersionCheck::Ready { tool, .. } => tool.ui_file("style.css").unwrap(),
        other => panic!("there is no version to move to: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_made_it_is_the_only_author_until_they_accept_another() {
    let dir = tempfile::tempdir().unwrap();
    let both = Box::pin(MartaAndJoan::open(dir.path())).await;
    let (marta, joan) = (both.marta.versions(), both.joan.versions());

    assert!(marta.is_author().unwrap());
    assert!(!joan.is_author().unwrap());
    let nameless = joan.ask_to_be_author(goes_by("  ")).await;
    assert!(matches!(refusal(nameless), VersionRefusal::NoName));
    let asking = marta.ask_to_be_author(goes_by("Marta")).await;
    assert!(matches!(refusal(asking), VersionRefusal::IsAnAuthorAlready));

    let request = ask(&both.joan, &both.marta, "Joan").await;
    assert!(joan.is_waiting_to_be_author().unwrap());
    let himself = joan.accept_author(request, goes_by("Joan")).await;
    assert!(matches!(
        refusal(himself),
        VersionRefusal::OnlyAuthorsChooseAuthors
    ));
    marta
        .accept_author(request, goes_by("Marta"))
        .await
        .unwrap();

    until("Joan hears that he is an author", async || {
        let authors = joan.list_authors().await.unwrap();
        let mut names: Vec<_> = authors.into_iter().filter_map(|it| it.name).collect();
        names.sort();
        (names == ["Joan", "Marta"]).then_some(())
    })
    .await;
    assert!(joan.is_author().unwrap());
    assert!(!joan.is_waiting_to_be_author().unwrap());
    assert!(marta.list_author_requests().await.unwrap().is_empty());

    let edited = with_file(&both.joan, "ui/style.css", "h1 { color: teal }");
    joan.publish_new_version(edited).await.unwrap();
    until_main_has(&both.marta, 2).await;
    let newest = newest_from_its_own(&both.marta).await;
    assert_eq!(style_of(&newest), b"h1 { color: teal }");
    both.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_who_was_declined_may_ask_again() {
    let dir = tempfile::tempdir().unwrap();
    let both = Box::pin(MartaAndJoan::open(dir.path())).await;
    let first = ask(&both.joan, &both.marta, "Joan").await;
    both.marta.versions().decline_author(first).await.unwrap();
    until("Joan hears the answer", async || {
        let is_waiting = both.joan.versions().is_waiting_to_be_author().unwrap();
        (!is_waiting).then_some(())
    })
    .await;
    assert!(!both.joan.versions().is_author().unwrap());

    let second = ask(&both.joan, &both.marta, "Joan Puig").await;
    let accepting = both
        .marta
        .versions()
        .accept_author(second, goes_by("Marta"));
    accepting.await.unwrap();
    until_authors(&both.joan, 2).await;
    both.close().await;
}

/// Each publishes before hearing of the other's.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_moves_to_the_other_of_two_versions_until_an_author_merges_them() {
    let dir = tempfile::tempdir().unwrap();
    let both = Box::pin(MartaAndJoan::open_with_both_authors(dir.path())).await;
    let pere = Credentials::generate();
    let pere = open_through(&both.relay, dir.path(), "pere", &pere, &both.martas).await;
    until_writable(&pere).await;

    let marta_dir = dir.path().join("marta");
    let MartaAndJoan {
        relay,
        martas,
        marta,
        joan,
        ..
    } = both;
    marta.close().await;
    // Without relays: she does not hear of Joan's.
    let marta = open_list(&marta_dir, &martas, &martas).await;
    let red = with_file(&marta, "ui/style.css", "h1 { color: red }");
    let red = marta.versions().publish_new_version(red).await.unwrap();
    let blue = with_file(&joan, "ui/blue.css", "h1 { color: blue }");
    let blue = joan.versions().publish_new_version(blue).await.unwrap();
    until_main_has(&pere, 2).await;
    marta.close().await;
    let marta = open_list_through(&marta_dir, &martas, &martas, Some(relay.relays())).await;
    for node in [&marta, &joan, &pere] {
        until_main_has(node, 3).await;
    }

    for (node, own) in [(&marta, &red), (&joan, &blue)] {
        assert!(node.versions().version_to_merge().unwrap().is_some());
        let known = node.versions().known_versions().await.unwrap();
        assert!(known.has_versions_to_merge);
        let running = own.bundle().hash();
        let newest = node.versions().check_newest_version(running).await.unwrap();
        assert_eq!(newest, NewestVersionCheck::UpToDate);
    }
    // She goes on from hers, and there are still two to merge.
    let crimson = with_file(&marta, "ui/style.css", "h1 { color: crimson }");
    let publishing = marta.versions().publish_new_version(crimson).await;
    let red = publishing.unwrap();
    for node in [&joan, &pere] {
        until_main_has(node, 4).await;
    }
    assert_eq!(joan.versions().main_history().unwrap().newest().len(), 2);
    // He moved to Joan's, the first he heard of.
    let blues = blue.bundle().hash();
    let newest = pere.versions().check_newest_version(blues).await.unwrap();
    assert_eq!(newest, NewestVersionCheck::UpToDate);
    let known = pere.versions().known_versions().await.unwrap();
    assert!(!known.has_versions_to_merge);

    let (other, bundles) = joan.versions_to_merge(PATIENCE).await.unwrap();
    assert_eq!(bundles.merge_base.hash(), joan.tool().bundle().hash());
    assert_eq!(bundles.other.hash(), red.bundle().hash());
    let mut files = blue.bundle().files().clone();
    let reds_style = red.ui_file("style.css").unwrap();
    files.insert("ui/style.css".to_string(), reds_style.to_vec());
    let merging = joan
        .versions()
        .publish_merge(other, ToolBundle::new(files).unwrap());
    let merged = merging.await.unwrap();

    for (node, own) in [(&marta, &red), (&joan, &blue), (&pere, &blue)] {
        let running = own.bundle().hash();
        let moved_to = until("everyone moves to the merged version", async || match node
            .versions()
            .check_newest_version(running)
            .await
            .unwrap()
        {
            NewestVersionCheck::Ready { bundle, .. } => Some(bundle),
            _ => None,
        })
        .await;
        assert_eq!(moved_to, merged.bundle().hash());
        assert!(node.versions().version_to_merge().unwrap().is_none());
    }
    for node in [marta, joan, pere] {
        node.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_who_is_no_longer_an_author_publishes_nothing_more() {
    let dir = tempfile::tempdir().unwrap();
    let both = Box::pin(MartaAndJoan::open_with_both_authors(dir.path())).await;
    let (marta, joan) = (both.marta.versions(), both.joan.versions());

    joan.remove_author(key_of(&both.martas)).await.unwrap();
    until_authors(&both.marta, 1).await;
    assert!(!marta.is_author().unwrap());
    let edited = with_file(&both.marta, "ui/style.css", "h1 { color: teal }");
    let publishing = marta.publish_new_version(edited).await;
    assert!(matches!(
        refusal(publishing),
        VersionRefusal::OnlyAuthorsPublish
    ));
    let leaving = joan.remove_author(key_of(&both.joans)).await;
    assert!(matches!(
        refusal(leaving),
        VersionRefusal::TheLastAuthorStays
    ));
    both.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn its_authors_are_known_with_the_node_closed() {
    let dir = tempfile::tempdir().unwrap();
    let both = Box::pin(MartaAndJoan::open_with_both_authors(dir.path())).await;
    let mut authors = vec![key_of(&both.martas), key_of(&both.joans)];
    both.close().await;

    let mut known: Vec<Author> = tool_node::tool_authors_in(&dir.path().join("joan")).unwrap();
    authors.sort();
    known.sort();
    assert_eq!(known, authors);
}
