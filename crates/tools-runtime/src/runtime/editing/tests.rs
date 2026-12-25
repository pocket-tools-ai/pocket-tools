//! Between devices that only meet through a relay: anyone who has a tool
//! edits it, with the whole edited bundle a coding agent would hand back.
//! The author's edit is a version; anyone else's goes to the author, and
//! runs nowhere until the author accepts it, on the newest version, or
//! declines it.

use tool::{NetworkId, testing::TestTool};
use tool_node::OpHash;
use tool_store::RequestState;

use crate::{
    EditOutcome, RequestBundles, ToolChangeRequests, ToolsChange, ToolsRuntimeError,
    testing::{
        Device, MemRelay, add_item, page_of, record, reopen_on_newer_version, restyled,
        shopping_list, told, until, until_items, with_quantities,
    },
};

/// Edits the tool as someone who is not its author: the edit goes to the
/// author. Gives the change request's hash.
async fn ask_for(device: &Device, tool_id: NetworkId, files: TestTool) -> OpHash {
    // The change request is made on the version the device runs, which has
    // to have arrived from the author.
    let node = device.tools.open(tool_id).await.unwrap();
    until("the author's version reaches the device", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    device.tools.close(tool_id).await;
    let outcome = device.tools.edit(tool_id, files.bundle()).await.unwrap();
    assert_eq!(outcome, EditOutcome::Requested);
    requests_of(device, tool_id).await.mine.unwrap().hash
}

async fn newest_version_parent_count(device: &Device, tool_id: NetworkId) -> usize {
    let node = device.tools.open(tool_id).await.unwrap();
    let newest = node.versions().list_versions().unwrap().pop().unwrap();
    device.tools.close(tool_id).await;
    newest.parents.len()
}

async fn requests_of(device: &Device, tool_id: NetworkId) -> ToolChangeRequests {
    device.tools.tool_change_requests(tool_id).await.unwrap()
}

/// Catches up until `check` holds of what the device knows of the tool's
/// change requests.
async fn until_requests(
    device: &Device,
    tool_id: NetworkId,
    what: &str,
    check: impl Fn(&ToolChangeRequests) -> bool,
) -> ToolChangeRequests {
    until(what, async || {
        device.tools.open(tool_id).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        device.tools.close(tool_id).await;
        let requests = requests_of(device, tool_id).await;
        check(&requests).then_some(requests)
    })
    .await
}

/// The change request brought onto the newest version, as the editor would
/// show it to the author.
async fn draft(author: &Device, tool_id: NetworkId, change_request: OpHash) -> tool_editor::Merged {
    let RequestBundles {
        merge_base,
        requested,
    } = author
        .tools
        .change_request_bundles(tool_id, change_request)
        .await
        .unwrap();
    let newest = author.tools.get(tool_id).await.unwrap();
    tool_editor::merge(&merge_base, newest.bundle(), &requested)
}

/// Waits until the change request reaches the author, and accepts it as the
/// draft brings it onto the newest version.
async fn accept(author: &Device, tool_id: NetworkId, change_request: OpHash) {
    until_requests(
        author,
        tool_id,
        "the change request reaches the author",
        |requests| {
            requests
                .waiting
                .iter()
                .any(|request| request.hash == change_request)
        },
    )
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
    // Nothing changes for Joan until Marta accepts it, not even the look:
    // only what Joan asked for.
    assert_eq!(
        joan.tools.snapshot().changed_since(&joans_before),
        vec![ToolsChange::ToolChangeRequests { tool_id: joans }]
    );
    assert_eq!(record(&joan, joans), before);
    assert_eq!(page_of(&joan, joans).await, "<h1>Hola</h1>");
    add_item(&joan, joans, "pa").await;
    assert_eq!(record(&joan, joans), before);
    joan.tools.close(joans).await;
    let joans_requests = requests_of(&joan, joans).await;
    assert!(!joan.tools.tool_info(joans).await.unwrap().is_author);
    assert!(joans_requests.waiting.is_empty());
    let mine = joans_requests.mine.unwrap();
    assert_eq!(
        (mine.hash, mine.state),
        (change_request, RequestState::Waiting)
    );

    // It reaches Marta, who is shown which files it changes.
    let martas = until_requests(
        &marta,
        compra,
        "the change request reaches the author",
        |requests| {
            requests
                .waiting
                .first()
                .is_some_and(|request| request.changed_files.is_some())
        },
    )
    .await;
    told(
        &mut martas_changes,
        &[ToolsChange::ToolChangeRequests { tool_id: compra }],
    )
    .await;
    assert!(marta.tools.tool_info(compra).await.unwrap().is_author);
    assert!(martas.mine.is_none());
    let request = &martas.waiting[0];
    assert!(!request.changes_rules && !request.is_behind_main);
    assert_eq!(
        request.changed_files.as_deref(),
        Some(&["ui/index.html".to_string()][..])
    );

    // Only the author accepts it; then it is the tool's newest version.
    let not_the_author = pere
        .tools
        .accept_change_request(peres, change_request, restyled().bundle())
        .await;
    assert!(matches!(not_the_author, Err(ToolsRuntimeError::Refused(_))));
    accept(&marta, compra, change_request).await;
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    // Nothing was published since: it is the very version Joan made.
    assert_eq!(newest_version_parent_count(&marta, compra).await, 1);
    until("accepting closes it", async || {
        requests_of(&marta, compra)
            .await
            .waiting
            .is_empty()
            .then_some(())
    })
    .await;
    let accepted = record(&marta, compra).bundle_hash;

    // Joan gets it when opening the tool, as everyone does, with the data,
    // and sees it accepted.
    assert_eq!(reopen_on_newer_version(&joan, joans).await, accepted);
    assert_eq!(page_of(&joan, joans).await, "<h1>Llista</h1>");
    until_requests(&joan, joans, "Joan hears it was accepted", |requests| {
        requests
            .mine
            .as_ref()
            .is_some_and(|mine| mine.state == RequestState::Accepted)
    })
    .await;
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

    let martas = until_requests(
        &marta,
        compra,
        "the change request reaches the author",
        |requests| !requests.waiting.is_empty(),
    )
    .await;
    assert!(martas.waiting[0].changes_rules && !martas.waiting[0].is_behind_main);
    accept(&marta, compra, change_request).await;

    // Now it is the tool's, for Joan too, and what was written stays.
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

    // Marta changes the rules meanwhile.
    marta
        .tools
        .edit(compra, with_quantities().bundle())
        .await
        .unwrap();
    let new_rules = marta.tools.get(compra).await.unwrap().rules_hash();

    // Joan's look comes over, and Marta's rules stay.
    let martas = until_requests(
        &marta,
        compra,
        "the change request reaches the author",
        |requests| !requests.waiting.is_empty(),
    )
    .await;
    assert!(martas.waiting[0].is_behind_main && !martas.waiting[0].changes_rules);
    accept(&marta, compra, change_request).await;
    let accepted = marta.tools.get(compra).await.unwrap();
    assert_eq!(accepted.rules_hash(), new_rules);
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    // It was made from Marta's and from Joan's.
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

    // Joan goes on from what was asked for, before Marta answers.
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
        .create_change_request(bundle, rules, asked.version.hash())
        .await
        .unwrap();
    joan.tools.close(joans).await;

    accept(&marta, compra, one).await;
    accept(&marta, compra, other).await;
    let newest = marta.tools.get(compra).await.unwrap();
    assert_eq!(newest.ui_file("index.html").unwrap(), b"<h1>Llista</h1>");
    assert_eq!(newest.ui_file("later.css").unwrap(), b"h1 { color: red }");
    // Nothing was published in between: they are the versions Joan made.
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

    // Marta changes the same file meanwhile.
    let another_look = shopping_list().ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .edit(compra, another_look.bundle())
        .await
        .unwrap();
    until_requests(
        &marta,
        compra,
        "the change request reaches the author",
        |requests| !requests.waiting.is_empty(),
    )
    .await;
    let draft = draft(&marta, compra, change_request).await;
    // Until it is resolved, the file is Marta's.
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
    until_requests(
        &marta,
        compra,
        "the change request reaches the author",
        |requests| !requests.waiting.is_empty(),
    )
    .await;

    // Only the author declines.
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
    until("the decline closes it", async || {
        requests_of(&marta, compra)
            .await
            .waiting
            .is_empty()
            .then_some(())
    })
    .await;
    let accepting = marta
        .tools
        .accept_change_request(compra, change_request, restyled().bundle())
        .await;
    assert!(matches!(accepting, Err(ToolsRuntimeError::Refused(_))));

    until_requests(&joan, joans, "Joan hears it was declined", |requests| {
        requests
            .mine
            .as_ref()
            .is_some_and(|mine| mine.state == RequestState::Declined)
    })
    .await;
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

    let published = marta.tools.edit(compra, restyled().bundle()).await.unwrap();
    assert!(matches!(published, EditOutcome::Published(_)));
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    add_item(&marta, compra, "pa").await;
    let martas_key = marta.author();
    let both = [(martas_key, "pomes"), (martas_key, "pa")];
    until_items(&marta, compra, &both).await;
    marta.close().await;
}
