//! Between a tool's author and someone who customized it: the customization runs
//! at once and only on their device, and follows the author's versions as far as
//! it can.

use serde_json::json;
use tool::{ToolId, testing::TestTool};
use tool_store::RequestState;

use super::CustomizationState;
use crate::{
    ToolsChange, ToolsRuntimeError,
    testing::{
        Device, MemRelay, add_item, page_of, record, reopen_on_newer_version, restyled,
        shopping_list, try_add_item, until, until_items, with_quantities,
    },
};

async fn style_of(device: &Device, tool_id: ToolId) -> String {
    let tool = device.tools.compiled_tool(tool_id).await.unwrap();
    let style = tool.ui_file("style.css").unwrap();
    String::from_utf8(style.to_vec()).unwrap()
}

fn authors_version(device: &Device, tool_id: ToolId) -> tool::BundleHash {
    record(device, tool_id).bundle_hash
}

async fn state(device: &Device, tool_id: ToolId) -> Option<CustomizationState> {
    device.tools.tool_info(tool_id).await.unwrap().customization
}

async fn customize(device: &Device, tool_id: ToolId, files: TestTool) {
    let made_on = authors_version(device, tool_id);
    let customizing = device.tools.customize(tool_id, files.bundle(), made_on);
    customizing.await.unwrap();
}

/// Marta's shopping list, on Joan's device too, who retitled it for himself.
async fn joans_customization() -> (Device, Device, ToolId) {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    assert_eq!(joan.install_shared(marta.share(compra).await).await, compra);
    customize(&joan, compra, restyled()).await;
    (marta, joan, compra)
}

async fn propose(device: &Device, tool_id: ToolId, files: TestTool) -> tool::OpHash {
    let proposing =
        device
            .tools
            .create_change_request(tool_id, files.bundle(), "Llista.".to_string());
    proposing.await.unwrap()
}

async fn open_until_versions_arrive(device: &Device, tool_id: ToolId) {
    device.tools.open(tool_id).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    device.tools.close(tool_id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_runs_at_once_on_the_same_data_and_nobody_else_gets_it() {
    let (marta, joan, compra) = joans_customization().await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    // What its frame loads, and what tells the interface to load it anew.
    let served = joan.tools.tool_file(compra, "index.html").await.unwrap();
    assert_eq!(served, b"<h1>Llista</h1>");
    let listed = joan.tools.installed_tools().await.remove(0);
    assert_eq!(listed.customization, Some(CustomizationState::Applied));
    let node = joan.tools.open(compra).await.unwrap();
    assert_eq!(listed.running_bundle, node.tool().bundle().hash());

    // They still write to each other, under the same rules.
    add_item(&marta, compra, "pomes").await;
    add_item(&joan, compra, "pa").await;
    let both = [(marta.author(), "pomes"), (joan.author(), "pa")];
    until_items(&joan, compra, &both).await;
    until_items(&marta, compra, &both).await;

    // What Joan passes on is Marta's version, as a link or as a file.
    let martas = authors_version(&marta, compra);
    assert_ne!(listed.running_bundle, martas);
    assert_eq!(authors_version(&joan, compra), martas);
    assert_eq!(joan.share(compra).await, martas);
    let file = joan.tools.pack_as_tool_file(compra).await.unwrap();
    let file = tool::ToolBundle::from_zip(&file, 1 << 20).unwrap();
    assert_eq!(file.hash(), martas);
    assert_eq!(page_of(&marta, compra).await, "<h1>Hola</h1>");
    let to_answer = marta.tools.change_requests_to_answer(compra).await.unwrap();
    assert!(to_answer.is_empty());
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_can_be_called_something_else_by_one_person() {
    let (marta, joan, compra) = joans_customization().await;
    customize(
        &joan,
        compra,
        restyled().name("La meva llista").icon("<svg>L</svg>"),
    )
    .await;
    let listed = joan.tools.installed_tools().await.remove(0);
    assert_eq!(listed.manifest.unwrap().name, "La meva llista");
    assert_eq!(joan.tools.tool_icon(compra).await.unwrap(), b"<svg>L</svg>");
    let listed = marta.tools.installed_tools().await.remove(0);
    assert_eq!(listed.manifest.unwrap().name, "Compra");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_the_customization_goes_back_to_the_authors_version() {
    let (marta, joan, compra) = joans_customization().await;
    let before = joan.tools.snapshot();
    joan.tools.remove_customization(compra).await.unwrap();
    assert_eq!(state(&joan, compra).await, None);
    assert_eq!(page_of(&joan, compra).await, "<h1>Hola</h1>");
    assert_eq!(
        joan.tools.snapshot().changed_since(&before),
        vec![
            ToolsChange::InstalledTools,
            ToolsChange::Tool { tool_id: compra }
        ]
    );

    // Changing it back to the author's version is going back too.
    for files in [restyled(), shopping_list()] {
        customize(&joan, compra, files).await;
    }
    assert_eq!(state(&joan, compra).await, None);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_follows_the_authors_changes_to_other_files() {
    let (marta, joan, compra) = joans_customization().await;
    let green = shopping_list().ui("style.css", "h1 { color: green }");
    let publishing = marta
        .tools
        .publish_new_version(compra, green.clone().bundle());
    publishing.await.unwrap();
    let martas = reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    assert_eq!(style_of(&joan, compra).await, "h1 { color: green }");
    assert_eq!(authors_version(&joan, compra), martas);

    // Once the author has the same, it is no customization any more.
    let same = green.ui("index.html", "<h1>Llista</h1>");
    marta
        .tools
        .publish_new_version(compra, same.bundle())
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(state(&joan, compra).await, None);
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_proposed_and_accepted_is_the_authors_and_no_customization() {
    let (marta, joan, compra) = joans_customization().await;
    let proposed = propose(&joan, compra, restyled()).await;
    let bundles = until("the request reaches Marta", async || {
        open_until_versions_arrive(&marta, compra).await;
        let bundles = marta.tools.change_request_bundles(compra, proposed).await;
        bundles.ok()
    })
    .await;
    // Made on Marta's version, not on what Joan runs.
    assert_eq!(bundles.merge_base.hash(), authors_version(&marta, compra));
    let newest = marta.tools.compiled_tool(compra).await.unwrap();
    let merged = tool_editor::merge(&bundles.merge_base, newest.bundle(), &bundles.requested);
    let accepting = marta
        .tools
        .accept_change_request(compra, proposed, merged.files);
    accepting.await.unwrap();

    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(state(&joan, compra).await, None);
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_diverges_where_the_author_changed_the_same_files() {
    let (marta, joan, compra) = joans_customization().await;
    let greeting = shopping_list().ui("index.html", "<h1>Bon dia</h1>");
    let publishing = marta.tools.publish_new_version(compra, greeting.bundle());
    publishing.await.unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Diverged)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Bon dia</h1>");
    let listed = joan.tools.installed_tools().await.remove(0);
    assert_eq!(listed.running_bundle, authors_version(&joan, compra));

    let merging = joan.tools.customization_to_merge(compra).await.unwrap();
    let merging = merging.expect("it diverged");
    let conflict = &merging.merged.conflicts[0];
    assert_eq!(conflict.path, "ui/index.html");
    let side = |side: &Option<Vec<u8>>| String::from_utf8(side.clone().unwrap()).unwrap();
    assert_eq!(side(&conflict.base), "<h1>Hola</h1>");
    assert_eq!(side(&conflict.newest), "<h1>Bon dia</h1>");
    assert_eq!(side(&conflict.request), "<h1>Llista</h1>");

    let both = shopping_list().ui("index.html", "<h1>Bon dia, llista</h1>");
    let made_on = merging.authors_version.bundle().hash();
    let merged = joan.tools.customize(compra, both.bundle(), made_on);
    merged.await.unwrap();
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert!(
        joan.tools
            .customization_to_merge(compra)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Bon dia, llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_came_while_a_customization_was_made_is_not_undone() {
    let (marta, joan, compra) = joans_customization().await;
    let made_on = authors_version(&joan, compra);
    let green = shopping_list().ui("style.css", "h1 { color: green }");
    let publishing = marta.tools.publish_new_version(compra, green.bundle());
    publishing.await.unwrap();
    reopen_on_newer_version(&joan, compra).await;

    // From before it came: without what it brought.
    let mine = shopping_list().ui("index.html", "<h1>Mercat</h1>");
    let customizing = joan.tools.customize(compra, mine.bundle(), made_on);
    customizing.await.unwrap();
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Mercat</h1>");
    assert_eq!(style_of(&joan, compra).await, "h1 { color: green }");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_diverges_on_new_rules_and_the_authors_version_runs() {
    let (marta, joan, compra) = joans_customization().await;
    let publishing = marta
        .tools
        .publish_new_version(compra, with_quantities().bundle());
    publishing.await.unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Diverged)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Hola</h1>");
    // Under the new rules, as everyone.
    let payload = json!({ "text": "pa", "quantity": 2 });
    try_add_item(&joan, compra, payload).await.unwrap();
    joan.tools.close(compra).await;

    // It is all still there for whoever merges it, also after a version more.
    let more = with_quantities().file("AGENTS.md", "Notes");
    marta
        .tools
        .publish_new_version(compra, more.bundle())
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Diverged)
    );
    let merging = joan.tools.customization_to_merge(compra).await.unwrap();
    let merging = merging.expect("it diverged");
    assert!(merging.merged.conflicts.is_empty());
    let files = merging.merged.files;
    assert_eq!(files.ui_file("index.html").unwrap(), b"<h1>Llista</h1>");
    assert_eq!(files.files()["AGENTS.md"], b"Notes");

    let made_on = merging.authors_version.bundle().hash();
    joan.tools.customize(compra, files, made_on).await.unwrap();
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rules_and_the_authors_own_tool_cannot_be_customized() {
    let (marta, joan, compra) = joans_customization().await;
    let made_on = authors_version(&joan, compra);
    let refused = joan
        .tools
        .customize(compra, with_quantities().bundle(), made_on)
        .await;
    assert!(matches!(refused, Err(ToolsRuntimeError::Refused(_))));
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    let made_on = authors_version(&marta, compra);
    let refused = marta
        .tools
        .customize(compra, restyled().bundle(), made_on)
        .await;
    assert!(matches!(refused, Err(ToolsRuntimeError::Refused(_))));
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_from_a_customized_tool_replaces_those_still_waiting() {
    let (marta, joan, compra) = joans_customization().await;
    let first = propose(&joan, compra, restyled()).await;
    let green = restyled().ui("style.css", "h1 { color: green }");
    customize(&joan, compra, green.clone()).await;
    let second = propose(&joan, compra, green).await;

    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    let mine: Vec<_> = mine.iter().map(|it| (it.hash, it.state)).collect();
    assert_eq!(mine, [(second, RequestState::Waiting)]);
    let to_answer = until("Marta has only the newest to answer", async || {
        open_until_versions_arrive(&marta, compra).await;
        let to_answer = marta.tools.change_requests_to_answer(compra).await.unwrap();
        (to_answer.len() == 1 && to_answer[0].hash == second).then_some(to_answer)
    })
    .await;
    assert_ne!(to_answer[0].hash, first);
    marta.close().await;
    joan.close().await;
}
