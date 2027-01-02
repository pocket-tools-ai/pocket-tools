use tool::{ToolId, testing::TestTool};
use tool_node::OpHash;
use tool_store::RequestState;

use crate::{
    BundlesToMerge, ChangeRequestInfo, MyChangeRequest, RequestNews, RequestWording, ToolsChange,
    ToolsRuntimeError,
    testing::{
        Device, MemRelay, add_item, page_of, record, reopen_on_newer_version, restyled,
        shopping_list, until, until_items, wait_for_changes, with_quantities,
    },
};

async fn ask_for(device: &Device, tool_id: ToolId, files: TestTool) -> OpHash {
    let asking = device.tools.create_change_request(
        tool_id,
        files.bundle(),
        RequestWording {
            title: "Llista".to_string(),
            summary: "Diu Llista.".to_string(),
        },
    );
    asking.await.unwrap();
    my_newest_request(device, tool_id).await.hash
}

async fn newest_version_parent_count(device: &Device, tool_id: ToolId) -> usize {
    let node = device.tools.open(tool_id).await.unwrap();
    let newest = node.versions().list_versions().unwrap().pop().unwrap();
    device.tools.close(tool_id).await;
    newest.parents.len()
}

async fn my_newest_request(device: &Device, tool_id: ToolId) -> MyChangeRequest {
    let mine = device.tools.my_change_requests(tool_id).await.unwrap();
    mine.into_iter().next().expect("it asked for a change")
}

async fn open_until_versions_arrive(device: &Device, tool_id: ToolId) {
    device.tools.open(tool_id).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    device.tools.close(tool_id).await;
}

async fn until_to_answer(
    author: &Device,
    tool_id: ToolId,
    check: impl Fn(&[ChangeRequestInfo]) -> bool,
) -> Vec<ChangeRequestInfo> {
    until("the change request reaches the author", async || {
        open_until_versions_arrive(author, tool_id).await;
        let to_answer = author.tools.change_requests_to_answer(tool_id).await;
        Some(to_answer.unwrap()).filter(|to_answer| check(to_answer))
    })
    .await
}

async fn until_nothing_to_answer(author: &Device, tool_id: ToolId) {
    until("answering it closes it", async || {
        let to_answer = author.tools.change_requests_to_answer(tool_id).await;
        to_answer.unwrap().is_empty().then_some(())
    })
    .await;
}

async fn until_my_request_is(device: &Device, tool_id: ToolId, state: RequestState) {
    until("whoever asked hears of the answer", async || {
        open_until_versions_arrive(device, tool_id).await;
        (my_newest_request(device, tool_id).await.state == state).then_some(())
    })
    .await;
}

async fn draft(author: &Device, tool_id: ToolId, change_request: OpHash) -> tool_editor::Merged {
    let BundlesToMerge {
        merge_base,
        other: requested,
    } = author
        .tools
        .change_request_bundles(tool_id, change_request)
        .await
        .unwrap();
    let newest = author.tools.compiled_tool(tool_id).await.unwrap();
    tool_editor::merge(&merge_base, newest.bundle(), &requested)
}

async fn accept(author: &Device, tool_id: ToolId, change_request: OpHash) {
    until_to_answer(author, tool_id, |to_answer| {
        to_answer
            .iter()
            .any(|request| request.hash == change_request)
    })
    .await;
    let draft = draft(author, tool_id, change_request).await;
    assert!(draft.conflicts.is_empty(), "{:?}", draft.conflicts);
    author
        .tools
        .accept_change_request(tool_id, change_request, draft.files)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_edit_of_the_look_waits_for_the_author_like_any_other() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let pere = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let link = marta.share(compra).await;
    let joans = joan.install_shared(link).await;
    let peres = pere.install_shared(link).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let martas_key = marta.author();
    until_items(&joan, joans, &[(martas_key, "pomes")]).await;
    joan.tools.close(joans).await;
    let before = record(&joan, joans);
    let joans_before = joan.tools.snapshot();
    let mut martas_changes = Box::pin(marta.tools.changes());

    let change_request = ask_for(&joan, joans, restyled()).await;
    assert_eq!(
        joan.tools.snapshot().changed_since(&joans_before),
        vec![ToolsChange::ToolChangeRequests { tool_id: joans }]
    );
    assert_eq!(record(&joan, joans), before);
    assert_eq!(page_of(&joan, joans).await, "<h1>Hola</h1>");
    add_item(&joan, joans, "pa").await;
    assert_eq!(record(&joan, joans), before);
    joan.tools.close(joans).await;
    assert!(!joan.tools.tool_info(joans).await.unwrap().is_author);
    let to_answer = joan.tools.change_requests_to_answer(joans).await;
    assert!(to_answer.unwrap().is_empty());
    let mine = my_newest_request(&joan, joans).await;
    assert_eq!(
        (mine.hash, mine.state),
        (change_request, RequestState::Waiting)
    );

    let to_answer = until_to_answer(&marta, compra, |to_answer| {
        to_answer
            .first()
            .is_some_and(|request| request.changed_files.is_some())
    })
    .await;
    wait_for_changes(
        &mut martas_changes,
        &[ToolsChange::ToolChangeRequests { tool_id: compra }],
    )
    .await;
    assert!(marta.tools.tool_info(compra).await.unwrap().is_author);
    let asked = marta.tools.my_change_requests(compra).await;
    assert!(asked.unwrap().is_empty());
    let request = &to_answer[0];
    assert_eq!(
        (request.title.as_str(), request.summary.as_str()),
        ("Llista", "Diu Llista.")
    );
    assert!(!request.changes_rules && !request.is_behind_main);
    assert_eq!(
        request.changed_files.as_deref(),
        Some(&["ui/index.html".to_string()][..])
    );

    let not_the_author = pere
        .tools
        .accept_change_request(peres, change_request, restyled().bundle())
        .await;
    assert!(matches!(not_the_author, Err(ToolsRuntimeError::Refused(_))));
    accept(&marta, compra, change_request).await;
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    // One parent: it is the very version Joan made.
    assert_eq!(newest_version_parent_count(&marta, compra).await, 1);
    until_nothing_to_answer(&marta, compra).await;
    let accepted = record(&marta, compra).bundle_hash;

    assert_eq!(reopen_on_newer_version(&joan, joans).await, accepted);
    assert_eq!(page_of(&joan, joans).await, "<h1>Llista</h1>");
    until_my_request_is(&joan, joans, RequestState::Accepted).await;
    assert_eq!(reopen_on_newer_version(&pere, peres).await, accepted);
    let joans_key = joan.author();
    let both = [(martas_key, "pomes"), (joans_key, "pa")];
    until_items(&pere, peres, &both).await;
    marta.close().await;
    joan.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_change_of_the_rules_waits_for_the_author() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    add_item(&joan, joans, "pa").await;
    joan.tools.close(joans).await;
    let before = record(&joan, joans);

    let change_request = ask_for(&joan, joans, with_quantities()).await;
    assert_eq!(record(&joan, joans), before);

    let to_answer = until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    assert!(to_answer[0].changes_rules && !to_answer[0].is_behind_main);
    accept(&marta, compra, change_request).await;

    let accepted = record(&marta, compra).bundle_hash;
    assert_eq!(reopen_on_newer_version(&joan, joans).await, accepted);
    let joans_key = joan.author();
    until_items(&joan, joans, &[(joans_key, "pa")]).await;
    until_items(&marta, compra, &[(joans_key, "pa")]).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_made_before_the_rules_changed_keeps_the_new_rules() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;

    marta
        .tools
        .publish_new_version(compra, with_quantities().bundle())
        .await
        .unwrap();
    let new_rules = marta
        .tools
        .compiled_tool(compra)
        .await
        .unwrap()
        .rules_hash();

    let to_answer = until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    assert!(to_answer[0].is_behind_main && !to_answer[0].changes_rules);
    accept(&marta, compra, change_request).await;
    let accepted = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(accepted.rules_hash(), new_rules);
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    // Two parents: Marta's version and Joan's.
    assert_eq!(newest_version_parent_count(&marta, compra).await, 2);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_on_top_of_another_is_accepted_after_it() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let one = ask_for(&joan, joans, restyled()).await;

    let node = joan.tools.open(joans).await.unwrap();
    let asked = node.versions().list_change_requests().unwrap().remove(0);
    let later = restyled()
        .ui("later.css", "h1 { color: red }")
        .bundle()
        .as_version_after(node.tool());
    let rules = later.rules_hash();
    let (bundle, _kept) = joan.tools.blobs.put_bundle(&later).await.unwrap();
    let other = node
        .versions()
        .create_change_request_with_bundle(
            bundle,
            rules,
            asked.version.hash(),
            String::new(),
            String::new(),
        )
        .await
        .unwrap();
    joan.tools.close(joans).await;

    accept(&marta, compra, one).await;
    accept(&marta, compra, other).await;
    let newest = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(newest.ui_file("index.html").unwrap(), b"<h1>Llista</h1>");
    assert_eq!(newest.ui_file("later.css").unwrap(), b"h1 { color: red }");
    assert_eq!(newest_version_parent_count(&marta, compra).await, 1);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_both_changed_is_left_for_the_coding_agent() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;

    let another_look = shopping_list().ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .publish_new_version(compra, another_look.bundle())
        .await
        .unwrap();
    until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    let draft = draft(&marta, compra, change_request).await;
    assert_eq!(
        draft.files.ui_file("index.html").unwrap(),
        b"<h1>Mercat</h1>"
    );
    assert_eq!(draft.conflicts.len(), 1);
    let conflict = &draft.conflicts[0];
    assert_eq!(conflict.path, "ui/index.html");
    assert_eq!(conflict.request.as_deref(), Some(&b"<h1>Llista</h1>"[..]));
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_declined_request_is_closed_for_everyone() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;
    until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;

    let not_the_author = joan
        .tools
        .decline_change_request(joans, change_request)
        .await;
    assert!(matches!(not_the_author, Err(ToolsRuntimeError::Refused(_))));
    let before = record(&marta, compra);
    marta
        .tools
        .decline_change_request(compra, change_request)
        .await
        .unwrap();
    assert_eq!(record(&marta, compra), before);
    until_nothing_to_answer(&marta, compra).await;
    let accepting = marta
        .tools
        .accept_change_request(compra, change_request, restyled().bundle())
        .await;
    assert!(matches!(accepting, Err(ToolsRuntimeError::Refused(_))));

    until_my_request_is(&joan, joans, RequestState::Declined).await;
    assert_eq!(page_of(&joan, joans).await, "<h1>Hola</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_edit_of_an_open_tool_applies_at_once() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;

    let publishing = marta.tools.publish_new_version(compra, restyled().bundle());
    publishing.await.unwrap();
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    add_item(&marta, compra, "pa").await;
    let martas_key = marta.author();
    let both = [(martas_key, "pomes"), (martas_key, "pa")];
    until_items(&marta, compra, &both).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answered_request_can_be_put_away_from_the_list_and_a_waiting_one_cannot() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;

    let waiting = joan
        .tools
        .dismiss_change_request(joans, change_request)
        .await;
    assert!(matches!(waiting, Err(ToolsRuntimeError::Refused(_))));
    until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    marta
        .tools
        .decline_change_request(compra, change_request)
        .await
        .unwrap();
    until_my_request_is(&joan, joans, RequestState::Declined).await;

    joan.tools
        .dismiss_change_request(joans, change_request)
        .await
        .unwrap();
    assert!(
        joan.tools
            .my_change_requests(joans)
            .await
            .unwrap()
            .is_empty()
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_author_hears_once_of_a_request_and_whoever_asked_once_of_its_answer() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;

    until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    let arrived = RequestNews::ChangeRequested {
        hash: change_request,
        title: "Llista".to_string(),
    };
    assert_eq!(marta.request_news(), [arrived]);
    assert_eq!(joan.request_news(), []);
    marta
        .tools
        .decline_change_request(compra, change_request)
        .await
        .unwrap();
    until_my_request_is(&joan, joans, RequestState::Declined).await;

    let answered = RequestNews::MyChangeAnswered {
        hash: change_request,
        title: "Llista".to_string(),
        state: RequestState::Declined,
    };
    assert_eq!(joan.request_news(), [answered]);
    open_until_versions_arrive(&joan, joans).await;
    assert_eq!(joan.request_news(), []);
    assert_eq!(marta.request_news(), []);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_answer_is_marked_seen_and_one_known_at_start_is_not_told_again() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;
    let is_seen = async |joan: &Device| my_newest_request(joan, joans).await.is_answer_seen;

    joan.tools
        .mark_change_request_answers_seen(joans, vec![change_request])
        .await
        .unwrap();
    assert!(!is_seen(&joan).await);
    accept(&marta, compra, change_request).await;
    until_my_request_is(&joan, joans, RequestState::Accepted).await;
    assert_eq!(joan.request_news().len(), 1);

    joan.as_if_started_again().await;
    open_until_versions_arrive(&joan, joans).await;
    assert_eq!(joan.request_news(), []);
    assert!(!is_seen(&joan).await);
    joan.tools
        .mark_change_request_answers_seen(joans, vec![change_request])
        .await
        .unwrap();
    assert!(is_seen(&joan).await);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_arrives_after_the_app_starts_again_is_told() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let change_request = ask_for(&joan, joans, restyled()).await;
    joan.as_if_started_again().await;

    until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    marta
        .tools
        .decline_change_request(compra, change_request)
        .await
        .unwrap();
    until_my_request_is(&joan, joans, RequestState::Declined).await;
    let told = joan.request_news();
    assert!(
        matches!(&told[..], [RequestNews::MyChangeAnswered { hash, .. }] if *hash == change_request),
        "{told:?}"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_edit_is_a_request_apart_and_the_author_takes_those_they_want() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    joan.install_shared(marta.share(compra).await).await;
    open_until_versions_arrive(&joan, compra).await;

    let look = ask_for(&joan, compra, restyled()).await;
    let name = ask_for(&joan, compra, shopping_list().name("Mercat")).await;
    let colour = shopping_list().ui("style.css", "h1 { color: green }");
    let colour = ask_for(&joan, compra, colour).await;
    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    assert_eq!(mine.len(), 3);
    assert!(
        mine.iter()
            .all(|request| request.state == RequestState::Waiting)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Hola</h1>");

    until_to_answer(&marta, compra, |to_answer| {
        to_answer.len() == 3
            && to_answer
                .iter()
                .all(|request| request.changed_files.is_some())
    })
    .await;
    accept(&marta, compra, name).await;
    accept(&marta, compra, look).await;
    let tool = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(tool.name(), "Mercat");
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    let left = marta.tools.change_requests_to_answer(compra).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].hash, colour);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_asks_is_pushed_the_answer_and_follows_the_versions_only_until_then() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let follows_versions = async |device: &Device| {
        let tool = device.tools.compiled_tool(compra).await.unwrap();
        let followed = device.tools.followed_topics().await.unwrap();
        followed[&tool.network_id()].contains(&tool.versions_topic_id())
    };
    let news_in = async |device: &Device, op: OpHash| {
        let tool = device.tools.compiled_tool(compra).await.unwrap();
        let reading = device.tools.with_node(tool, async |node| {
            node.request_news_once_valid(op).await.unwrap()
        });
        reading.await.unwrap()
    };
    assert!(!follows_versions(&joan).await);

    let declined = ask_for(&joan, joans, restyled()).await;
    assert!(follows_versions(&joan).await);
    until_to_answer(&marta, compra, |to_answer| !to_answer.is_empty()).await;
    let arrived = news_in(&marta, declined).await;
    assert!(matches!(arrived, Some(RequestNews::ChangeRequested { hash, .. }) if hash == declined));
    assert_eq!(news_in(&joan, declined).await, None);
    let tool = marta.tools.compiled_tool(compra).await.unwrap();
    let declining = marta.tools.with_node(tool, async |node| {
        let declining = node.versions().decline_change_request(declined);
        declining.await.unwrap()
    });
    let answer = declining.await.unwrap();
    until_my_request_is(&joan, joans, RequestState::Declined).await;
    let told = |hash, state| {
        let title = "Llista".to_string();
        Some(RequestNews::MyChangeAnswered { hash, title, state })
    };
    assert_eq!(
        news_in(&joan, answer).await,
        told(declined, RequestState::Declined)
    );
    assert_eq!(news_in(&marta, answer).await, None);
    assert!(!follows_versions(&joan).await);

    let accepted = ask_for(&joan, joans, with_quantities()).await;
    accept(&marta, compra, accepted).await;
    until_my_request_is(&joan, joans, RequestState::Accepted).await;
    let answer = last_head_of_main(&joan, joans);
    assert_eq!(
        news_in(&joan, answer).await,
        told(accepted, RequestState::Accepted)
    );
    assert!(!follows_versions(&joan).await);
    marta.close().await;
    joan.close().await;
}

/// The operation that published the newest version.
fn last_head_of_main(device: &Device, tool_id: ToolId) -> OpHash {
    let network_id = device.tools.tool_record(tool_id).unwrap().network_id;
    let dir = device.tools.data_folder.network_dir(network_id).unwrap();
    let database = rusqlite::Connection::open(dir.join("data.db")).unwrap();
    let hash: String = database
        .query_row(
            "SELECT hash FROM version_ops WHERE kind = 'set-branch-head' ORDER BY position DESC",
            [],
            |row| row.get(0),
        )
        .unwrap();
    hash.parse().unwrap()
}
