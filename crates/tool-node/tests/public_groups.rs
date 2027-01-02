mod fixtures;

use std::{path::Path, time::Duration};

use fixtures::{PRIVATE, PUBLIC, open_list_through, until_writable};
use serde_json::json;
use tool::{Author, TopicId};
use tool_node::{
    Access, Credentials, ToolNode, ToolNodeError, ToolTopic,
    testing::{MemRelay, ops_in},
};

const IN_TIME: Duration = Duration::from_secs(15);

async fn open(
    dir: &Path,
    credentials: &Credentials,
    author: &Credentials,
    relay: &MemRelay,
) -> ToolNode {
    let node = open_list_through(dir, credentials, author, Some(relay.relays())).await;
    until_writable(&node).await;
    node
}

async fn write(group: &ToolTopic, text: &str) -> Result<(), ToolNodeError> {
    let written = group.publish("add-item", json!({ "text": text }), Vec::new());
    written.await.map(|_| ())
}

fn texts(node: &ToolNode, group: TopicId) -> Vec<String> {
    let mut texts: Vec<String> = ops_in(node, group)
        .into_iter()
        .map(|op| op.written.payload["text"].as_str().unwrap().to_string())
        .collect();
    texts.sort();
    texts
}

async fn until_texts(node: &ToolNode, group: TopicId, expected: &[&str]) {
    let arrived = tokio::time::timeout(IN_TIME, async {
        while texts(node, group) != expected {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    if arrived.await.is_err() {
        panic!("{:?} instead of {expected:?}", texts(node, group));
    }
}

async fn until_members(group: &ToolTopic, expected: &[Author]) {
    let mut expected = expected.to_vec();
    expected.sort();
    let mut members = group.members().unwrap();
    let arrived = members.wait_for(|members| {
        members
            .iter()
            .map(|member| member.member)
            .eq(expected.iter().copied())
    });
    tokio::time::timeout(IN_TIME, arrived)
        .await
        .expect("the members changed in time")
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn everyone_reads_a_public_group_and_only_its_members_write() {
    let relay = MemRelay::default();
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (martas, joans) = (Credentials::generate(), Credentials::generate());
    let marta = open(dirs[0].path(), &martas, &martas, &relay).await;
    let joan = open(dirs[1].path(), &joans, &martas, &relay).await;

    let matches = marta.create_group("secrets", PUBLIC).await.unwrap();
    assert!(!matches.is_private().await.unwrap());
    write(&matches, "dissabte").await.unwrap();

    let joans_matches = joan.join_group("secrets", matches.id()).await.unwrap();
    until_texts(&joan, matches.id(), &["dissabte"]).await;
    until_members(&joans_matches, &[marta.author()]).await;
    assert!(matches!(
        write(&joans_matches, "diumenge").await,
        Err(ToolNodeError::MayNotWrite)
    ));

    let added = matches
        .add_member(&joan.author().to_string(), Access::Write)
        .await
        .unwrap();
    assert_eq!(added, joan.author());
    until_members(&joans_matches, &[marta.author(), joan.author()]).await;
    write(&joans_matches, "diumenge").await.unwrap();
    until_texts(&marta, matches.id(), &["dissabte", "diumenge"]).await;

    matches.remove_member(&joan.author()).await.unwrap();
    until_members(&joans_matches, &[marta.author()]).await;
    assert!(matches!(
        write(&joans_matches, "dilluns").await,
        Err(ToolNodeError::MayNotWrite)
    ));
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_comes_later_reads_what_someone_removed_wrote_while_in() {
    let relay = MemRelay::default();
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let (martas, joans, peres) = (
        Credentials::generate(),
        Credentials::generate(),
        Credentials::generate(),
    );
    let marta = open(dirs[0].path(), &martas, &martas, &relay).await;
    let joan = open(dirs[1].path(), &joans, &martas, &relay).await;
    let matches = marta.create_group("secrets", PUBLIC).await.unwrap();
    let joans_matches = joan.join_group("secrets", matches.id()).await.unwrap();
    matches
        .add_member(&joan.author().to_string(), Access::Write)
        .await
        .unwrap();
    until_members(&joans_matches, &[marta.author(), joan.author()]).await;
    write(&joans_matches, "diumenge").await.unwrap();
    until_texts(&marta, matches.id(), &["diumenge"]).await;
    matches.remove_member(&joan.author()).await.unwrap();
    until_members(&joans_matches, &[marta.author()]).await;

    let pere = open(dirs[2].path(), &peres, &martas, &relay).await;
    let peres_matches = pere.join_group("secrets", matches.id()).await.unwrap();
    until_texts(&pere, matches.id(), &["diumenge"]).await;
    until_members(&peres_matches, &[marta.author()]).await;
    for node in [&marta, &joan, &pere] {
        node.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_someone_who_was_never_let_in_writes_is_refused() {
    let relay = MemRelay::default();
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (martas, joans) = (Credentials::generate(), Credentials::generate());
    let marta = open(dirs[0].path(), &martas, &martas, &relay).await;
    let joan = open(dirs[1].path(), &joans, &martas, &relay).await;
    let matches = marta.create_group("secrets", PUBLIC).await.unwrap();
    let joans_matches = joan.join_group("secrets", matches.id()).await.unwrap();
    until_members(&joans_matches, &[marta.author()]).await;

    let sneaked = json!({ "text": "colat" });
    joans_matches
        .publish_without_being_a_member("add-item", sneaked)
        .await
        .unwrap();
    // Until Marta's device has all of Joan's.
    joan.wait_until_relay_has_everything(IN_TIME).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    write(&matches, "dissabte").await.unwrap();
    until_texts(&joan, matches.id(), &["dissabte"]).await;
    assert_eq!(texts(&marta, matches.id()), ["dissabte"]);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_is_what_it_was_when_opened_again() {
    let relay = MemRelay::default();
    let dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open(dir.path(), &martas, &martas, &relay).await;
    let public = marta.create_group("secrets", PUBLIC).await.unwrap().id();
    let private = marta.create_group("secrets", PRIVATE).await.unwrap().id();
    marta.close().await;

    let marta = open(dir.path(), &martas, &martas, &relay).await;
    for (id, is_private) in [(public, false), (private, true)] {
        let group = marta.get_open_topic(&id).unwrap();
        assert_eq!(group.is_private().await.unwrap(), is_private);
        until_members(&group, &[marta.author()]).await;
        write(&group, "encara").await.unwrap();
        until_texts(&marta, id, &["encara"]).await;
    }
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_private_group_asks_for_a_key_bundle() {
    let relay = MemRelay::default();
    let dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open(dir.path(), &martas, &martas, &relay).await;
    let secrets = marta.create_group("secrets", PRIVATE).await.unwrap();
    let joan = tool_node::author(&Credentials::generate().verifying_key()).to_string();
    let refused = secrets.add_member(&joan, Access::Write).await;
    assert!(matches!(refused, Err(ToolNodeError::NeedsKeyBundle)));
    marta.close().await;
}
