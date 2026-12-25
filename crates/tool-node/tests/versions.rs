//! What a tool alone, with no launcher, does with its versions: its author
//! edits it, anyone else asks them for a change, and they answer.

mod fixtures;

use std::time::Duration;

use fixtures::{open_list, open_list_through, until_writable};
use tool::ToolBundle;
use tool_node::{
    Credentials, EditOutcome, ToolNode, ToolNodeError, VersionRefusal,
    testing::{MemRelay, until},
};
use tool_store::RequestState;

const PATIENCE: Duration = Duration::from_secs(30);

fn with_file(node: &ToolNode, path: &str, contents: &str) -> ToolBundle {
    let mut files = node.tool().bundle().files().clone();
    files.insert(path.to_string(), contents.as_bytes().to_vec());
    ToolBundle::new(files).unwrap()
}

fn refusal<T: std::fmt::Debug>(refused: Result<T, ToolNodeError>) -> VersionRefusal {
    match refused {
        Err(ToolNodeError::Version(refusal)) => refusal,
        other => panic!("it was not refused: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_edit_is_the_newest_version() {
    let dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list(dir.path(), &martas, &martas).await;

    let unchanged = marta.versions().edit(marta.tool().bundle().clone()).await;
    assert!(matches!(refusal(unchanged), VersionRefusal::NothingChanged));

    let edited = with_file(&marta, "ui/style.css", "h1 { color: teal }");
    let outcome = marta.versions().edit(edited).await.unwrap();
    let EditOutcome::Published(newest) = outcome else {
        panic!("the author asks nobody");
    };
    assert_eq!(newest.ui_file("style.css").unwrap(), b"h1 { color: teal }");
    let versions = marta.versions().list_versions().unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].bundle, newest.bundle().hash());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn anyone_elses_edit_is_asked_of_the_author_who_answers_it() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list_through(martas_dir.path(), &martas, &martas, Some(relay.relays())).await;
    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;

    for css in ["h1 { color: red }", "h1 { color: blue }"] {
        let edited = with_file(&joan, "ui/style.css", css);
        let outcome = joan.versions().edit(edited).await.unwrap();
        assert_eq!(outcome, EditOutcome::Requested);
    }
    let waiting = until("both requests reach Marta", async || {
        let known = marta.versions().known_versions().await.unwrap();
        let requests = known.change_requests(marta.blobs().device()).await;
        let have_arrived = requests.waiting.len() == 2
            && requests.waiting.iter().all(|it| it.changed_files.is_some());
        have_arrived.then_some(requests.waiting)
    })
    .await;
    let changed = waiting[0].changed_files.as_deref().unwrap();
    assert_eq!(changed, ["ui/style.css"]);

    // Newest first: she declines the blue one, and accepts the red one.
    let (blue, red) = (waiting[0].hash, waiting[1].hash);
    let not_the_author = joan.versions().decline_change_request(blue).await;
    assert!(matches!(
        refusal(not_the_author),
        VersionRefusal::NotTheAuthor
    ));
    marta.versions().decline_change_request(blue).await.unwrap();
    let answered = marta.change_request_bundles(blue, PATIENCE).await;
    assert!(matches!(
        refusal(answered),
        VersionRefusal::NotWaitingForAnAnswer
    ));
    let bundles = marta.change_request_bundles(red, PATIENCE).await.unwrap();
    assert_eq!(bundles.merge_base.hash(), marta.tool().bundle().hash());
    let accepting = marta
        .versions()
        .accept_change_request(red, bundles.requested);
    let accepted = accepting.await.unwrap();
    assert_eq!(accepted.ui_file("style.css").unwrap(), b"h1 { color: red }");

    until("Joan hears of both answers", async || {
        let requests = joan.versions().list_change_requests().unwrap();
        let states: Vec<RequestState> = requests.iter().map(|request| request.state).collect();
        (states == [RequestState::Accepted, RequestState::Declined]).then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}
