//! Between devices that only meet through a mailbox: anyone who has a tool
//! edits it, with the whole edited bundle a coding agent would hand back.
//! The author's edit is a version; anyone else's goes to the author.

use std::collections::BTreeMap;

use crate::tools::{
    ChangeRequestInfo, EditOutcome, ToolsError,
    test_device::{
        Device, add_item, bundle, file_of, mailbox, record, reopen_on_newer_version, restyled,
        shopping_list, until, until_items, with_quantities,
    },
};

/// Edits the tool as someone who is not its author: the edit goes to the
/// author. Gives the change request's hash and whether it runs here already.
async fn ask_for(
    device: &Device,
    tool_id: &str,
    files: BTreeMap<String, Vec<u8>>,
    summary: &str,
) -> (String, bool) {
    match device.tools.edit(tool_id, bundle(files), summary).await {
        Ok(EditOutcome::Requested {
            change_request,
            applied,
        }) => (change_request, applied),
        other => panic!("the edit should have gone to the author: {other:?}"),
    }
}

/// Opens the author's tool until the change request reaches it, then closes
/// it again.
async fn until_asked(author: &Device, tool_id: &str, change_request: &str) -> ChangeRequestInfo {
    author.tools.open(tool_id).await.unwrap();
    let request = until("the change request reaches the author", async || {
        let requests = author.tools.change_requests(tool_id).await.unwrap();
        requests
            .into_iter()
            .find(|request| request.hash == change_request)
    })
    .await;
    author.tools.close(tool_id).await;
    request
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_edit_of_the_look_runs_for_them_and_goes_to_the_author() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let pere = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let link = marta.share(&compra).await;
    let joans = joan.install_link(&link).await;
    let peres = pere.install_link(&link).await;
    add_item(&marta, &compra, "pomes").await;
    marta.tools.close(&compra).await;
    let before = record(&joan, &joans);

    let (change_request, applied) =
        ask_for(&joan, &joans, restyled("Compra"), "Un títol més clar").await;
    // Joan uses it already, on the same data, and can keep writing.
    assert!(applied);
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    let edited = record(&joan, &joans);
    assert_eq!(edited.network_id, before.network_id);
    assert_eq!(edited.edited_from, Some(before.bundle_hash.clone()));
    let martas_key = marta.author();
    until_items(&joan, &joans, &[(martas_key.as_str(), "pomes")]).await;
    add_item(&joan, &joans, "pa").await;
    assert!(joan.tools.status(&joans).await.unwrap().local_edit);
    // What Joan shares is still the author's version: an edit of one's own
    // is not something anyone can install.
    assert_eq!(joan.share(&joans).await, link);
    joan.tools.close(&joans).await;

    // It reaches Marta, who is told what changed.
    let request = until_asked(&marta, &compra, &change_request).await;
    assert_eq!(request.author, joan.author());
    assert_eq!(request.summary, "Un títol més clar");
    assert!(!request.changes_rules && !request.outdated && request.acceptable);
    let status = marta.tools.status(&compra).await.unwrap();
    assert!(status.author);
    assert_eq!(status.open_change_requests, 1);

    // Only the author accepts it; then it is the tool's newest version.
    let not_the_author = pere
        .tools
        .accept_change_request(&peres, &change_request)
        .await;
    assert!(matches!(not_the_author, Err(ToolsError::Refused(_))));
    marta
        .tools
        .accept_change_request(&compra, &change_request)
        .await
        .unwrap();
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    assert!(
        marta
            .tools
            .change_requests(&compra)
            .await
            .unwrap()
            .is_empty()
    );
    let accepted = record(&marta, &compra).bundle_hash;

    // Everyone gets it, with the data.
    assert_eq!(reopen_on_newer_version(&pere, &peres).await, accepted);
    let joans_key = joan.author();
    let both = [(martas_key.as_str(), "pomes"), (joans_key.as_str(), "pa")];
    until_items(&pere, &peres, &both).await;
    // And Joan's edit is no longer Joan's own: it is the tool's. Nothing
    // changes on Joan's screen, so nothing is announced; the tool takes it
    // quietly when it closes.
    until("Joan's edit is the tool's version", async || {
        joan.tools.open(&joans).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        joan.tools.close(&joans).await;
        record(&joan, &joans).edited_from.is_none().then_some(())
    })
    .await;
    assert!(joan.announced.lock().unwrap().is_empty());
    assert_eq!(record(&joan, &joans).bundle_hash, accepted);
    marta.close().await;
    joan.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_change_of_the_rules_waits_for_the_author() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    add_item(&joan, &joans, "pa").await;
    joan.tools.close(&joans).await;
    let before = record(&joan, &joans);

    // It changes the rules everyone shares, so Joan does not move to it.
    let (change_request, applied) =
        ask_for(&joan, &joans, with_quantities("Compra"), "Quantitats").await;
    assert!(!applied);
    assert_eq!(record(&joan, &joans), before);
    assert_eq!(file_of(&joan, &joans, "index.html").await, "<h1>Hola</h1>");

    let request = until_asked(&marta, &compra, &change_request).await;
    assert!(request.changes_rules && !request.outdated && request.acceptable);
    marta
        .tools
        .accept_change_request(&compra, &change_request)
        .await
        .unwrap();

    // Now it is the tool's, for Joan too, and what was written stays.
    let accepted = record(&marta, &compra).bundle_hash;
    assert_eq!(reopen_on_newer_version(&joan, &joans).await, accepted);
    let joans_key = joan.author();
    until_items(&joan, &joans, &[(joans_key.as_str(), "pa")]).await;
    until_items(&marta, &compra, &[(joans_key.as_str(), "pa")]).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_of_the_look_gives_way_to_the_authors_next_version() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    let (change_request, applied) = ask_for(&joan, &joans, restyled("Compra"), "Títol").await;
    assert!(applied);

    // Marta changes the rules meanwhile.
    marta
        .tools
        .edit(&compra, bundle(with_quantities("Compra")), "")
        .await
        .unwrap();
    let martas = record(&marta, &compra).bundle_hash;
    assert_eq!(reopen_on_newer_version(&joan, &joans).await, martas);
    assert_eq!(record(&joan, &joans).edited_from, None);
    assert_eq!(file_of(&joan, &joans, "index.html").await, "<h1>Hola</h1>");

    // Joan's edit was made under the rules before: accepting it now would
    // quietly undo Marta's change of them.
    let request = until_asked(&marta, &compra, &change_request).await;
    assert!(request.outdated && !request.acceptable);
    let undoing = marta
        .tools
        .accept_change_request(&compra, &change_request)
        .await;
    assert!(
        matches!(undoing, Err(ToolsError::Refused(_))),
        "{undoing:?}"
    );
    assert_eq!(record(&marta, &compra).bundle_hash, martas);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_made_on_an_older_look_can_still_be_accepted() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    let (change_request, _) = ask_for(&joan, &joans, restyled("Compra"), "Títol").await;

    // Marta changes the look meanwhile: the rules are still the same.
    let mut another_look = shopping_list("Compra");
    another_look.insert("index.html".to_string(), b"<h1>Mercat</h1>".to_vec());
    marta
        .tools
        .edit(&compra, bundle(another_look), "")
        .await
        .unwrap();
    let request = until_asked(&marta, &compra, &change_request).await;
    assert!(request.outdated && request.acceptable && !request.changes_rules);
    marta
        .tools
        .accept_change_request(&compra, &change_request)
        .await
        .unwrap();
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_of_an_open_tool_waits_for_it_to_close() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, &compra, "pomes").await;

    // The tool is open, in its own window say: it is not swapped under it.
    let published = marta
        .tools
        .edit(&compra, bundle(restyled("Compra")), "")
        .await
        .unwrap();
    assert!(matches!(published, EditOutcome::Published { .. }));
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );
    assert_eq!(*marta.announced.lock().unwrap(), vec![compra.clone()]);
    add_item(&marta, &compra, "pa").await;

    marta.tools.close(&compra).await;
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    let martas_key = marta.author();
    let both = [(martas_key.as_str(), "pomes"), (martas_key.as_str(), "pa")];
    until_items(&marta, &compra, &both).await;
    marta.close().await;
}
