mod fixtures;

use std::time::Duration;

use fixtures::{open_list, open_list_through, until_writable};
use tool::ToolBundle;
use tool_node::{
    Credentials, ToolNode, ToolNodeError, VersionRefusal,
    testing::{MemRelay, until},
};
use tool_store::{MAX_TITLE_CHARS, RequestState};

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
async fn the_author_publishes_new_versions() {
    let dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list(dir.path(), &martas, &martas).await;

    let same = marta.tool().bundle().clone();
    let unchanged = marta.versions().publish_new_version(same).await;
    assert!(matches!(refusal(unchanged), VersionRefusal::NothingChanged));

    let edited = with_file(&marta, "ui/style.css", "h1 { color: teal }");
    let asked = marta
        .versions()
        .create_change_request(edited.clone(), String::new(), String::new())
        .await;
    assert!(matches!(
        refusal(asked),
        VersionRefusal::TheAuthorAsksNobody
    ));
    let newest = marta.versions().publish_new_version(edited).await.unwrap();
    assert_eq!(newest.ui_file("style.css").unwrap(), b"h1 { color: teal }");
    let versions = marta.versions().list_versions().unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].bundle, newest.bundle().hash());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn anyone_else_creates_change_requests_and_the_author_answers_them() {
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
        let published = joan.versions().publish_new_version(edited.clone()).await;
        assert!(matches!(
            refusal(published),
            VersionRefusal::OnlyTheAuthorPublishes
        ));
        let too_long = "a".repeat(MAX_TITLE_CHARS + 1);
        let asking = joan
            .versions()
            .create_change_request(edited.clone(), too_long, String::new());
        assert!(matches!(
            refusal(asking.await),
            VersionRefusal::TitleTooLong
        ));
        joan.versions()
            .create_change_request(edited, "Llista verda".to_string(), "Verd.".to_string())
            .await
            .unwrap();
    }
    let waiting = until("both requests reach Marta", async || {
        let known = marta.versions().known_versions().await.unwrap();
        let blobs = marta.blobs().blobs_of_every_tool();
        let waiting = known.change_requests_to_answer(blobs).await;
        let have_arrived =
            waiting.len() == 2 && waiting.iter().all(|it| it.changed_files.is_some());
        have_arrived.then_some(waiting)
    })
    .await;
    let changed = waiting[0].changed_files.as_deref().unwrap();
    assert_eq!(changed, ["ui/style.css"]);
    assert_eq!(waiting[0].title, "Llista verda");
    assert_eq!(waiting[0].summary, "Verd.");

    // Newest first.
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
    let declined = joan.versions().withdraw_change_request(blue).await;
    assert!(matches!(
        refusal(declined),
        VersionRefusal::NotWaitingForAnAnswer
    ));

    let green = with_file(&joan, "ui/style.css", "h1 { color: green }");
    let asked = joan
        .versions()
        .create_change_request(green, String::new(), String::new());
    let green = asked.await.unwrap();
    until("Marta hears of the third", async || {
        let requests = marta.versions().list_change_requests().unwrap();
        (requests.len() == 3).then_some(())
    })
    .await;
    let not_whoever_asked = marta.versions().withdraw_change_request(green).await;
    assert!(matches!(
        refusal(not_whoever_asked),
        VersionRefusal::NotWhoAsked
    ));
    joan.versions()
        .withdraw_change_request(green)
        .await
        .unwrap();
    until("Marta hears it was withdrawn", async || {
        let requests = marta.versions().list_change_requests().unwrap();
        let third = requests.iter().find(|request| request.hash == green)?;
        (third.state == RequestState::Withdrawn).then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}
