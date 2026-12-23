//! Between a tool's author and someone who has it their own way: what is
//! theirs runs at once and stays on their device, and follows the author's
//! versions as far as it can.

use std::collections::BTreeMap;

use tool::{NetworkId, ui};

use super::OwnState;
use crate::{
    changed::Changed,
    tools::{
        ToolsError,
        test_device::{
            Device, MemRelay, add, add_item, bundle, file_of, record, reopen_on_newer_version,
            restyled, shopping_list, until_items, with_quantities,
        },
    },
};

const PAGE: &str = ui!("index.html");

/// The files with one more, or another in its place.
fn with(
    mut files: BTreeMap<String, Vec<u8>>,
    path: &str,
    contents: &str,
) -> BTreeMap<String, Vec<u8>> {
    files.insert(path.to_string(), contents.as_bytes().to_vec());
    files
}

fn official(device: &Device, tool_id: NetworkId) -> tool::BundleHash {
    device.tools.official(tool_id).unwrap()
}

async fn state(device: &Device, tool_id: NetworkId) -> Option<OwnState> {
    device.tools.tool_info(tool_id).await.unwrap().own
}

/// Marta's shopping list, on Joan's device too, who made its title his.
async fn joans_own() -> (Device, Device, NetworkId) {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    assert_eq!(joan.install_link(&marta.share(compra).await).await, compra);
    joan.tools
        .keep_own(
            compra,
            bundle(restyled()),
            official(&joan, compra),
            vec!["Que digui Llista".to_string()],
        )
        .await
        .unwrap();
    (marta, joan, compra)
}

#[tokio::test(flavor = "multi_thread")]
async fn ones_own_runs_at_once_on_the_same_data_and_nobody_else_gets_it() {
    let (marta, joan, compra) = joans_own().await;
    assert_eq!(state(&joan, compra).await, Some(OwnState::Used));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Llista</h1>");
    // What its frame loads, and what tells the interface to load it anew.
    let served = joan.tools.tool_file(compra, "index.html").await.unwrap();
    assert_eq!(served, b"<h1>Llista</h1>");
    let listed = joan.tools.installed_tools().remove(0);
    let node = joan.tools.open(compra).await.unwrap();
    assert_eq!(listed.bundle, node.tool().bundle().hash());

    // They still write to each other, under the same rules.
    add_item(&marta, compra, "pomes").await;
    add_item(&joan, compra, "pa").await;
    let both = [(marta.author(), "pomes"), (joan.author(), "pa")];
    until_items(&joan, compra, &both).await;
    until_items(&marta, compra, &both).await;

    // What Joan passes on is Marta's version, as a link or as a file.
    let martas = record(&marta, compra).bundle_hash;
    assert_ne!(listed.bundle, martas);
    assert_eq!(joan.tools.share(compra).await.unwrap(), martas);
    let file = tool::ToolBundle::from_zip(&joan.tools.zip(compra).await.unwrap(), 1 << 20).unwrap();
    assert_eq!(file.hash(), martas);
    assert_eq!(file_of(&marta, compra, PAGE).await, "<h1>Hola</h1>");
    let requests = marta.tools.tool_change_requests(compra).await.unwrap();
    assert!(requests.waiting.is_empty());
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn going_back_to_the_authors_lets_go_of_ones_own() {
    let (marta, joan, compra) = joans_own().await;
    let before = joan.tools.snapshot();
    joan.tools.use_official(compra).await.unwrap();
    assert_eq!(state(&joan, compra).await, None);
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Hola</h1>");
    assert_eq!(
        joan.tools.snapshot().changed_since(&before),
        vec![Changed::InstalledTools, Changed::Tool { tool_id: compra }]
    );

    // Editing it back to what the author has is going back too.
    for files in [restyled(), shopping_list()] {
        joan.tools
            .keep_own(compra, bundle(files), official(&joan, compra), Vec::new())
            .await
            .unwrap();
    }
    assert_eq!(state(&joan, compra).await, None);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ones_own_follows_the_authors_changes_to_other_files() {
    let (marta, joan, compra) = joans_own().await;
    let style = ui!("style.css");
    let green = with(shopping_list(), style, "h1 { color: green }");
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(green.clone()))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(state(&joan, compra).await, Some(OwnState::Used));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Llista</h1>");
    assert_eq!(file_of(&joan, compra, style).await, "h1 { color: green }");

    // Once the author has the same, it is no longer Joan's own.
    let same = with(green, PAGE, "<h1>Llista</h1>");
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(same))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(state(&joan, compra).await, None);
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ones_own_goes_on_as_it_was_where_the_author_changed_the_same() {
    let (marta, joan, compra) = joans_own().await;
    let greeting = with(shopping_list(), PAGE, "<h1>Bon dia</h1>");
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(greeting))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(state(&joan, compra).await, Some(OwnState::ToCombine));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Llista</h1>");

    let combining = joan.tools.to_combine(compra).await.unwrap().unwrap();
    assert_eq!(combining.asked, ["Que digui Llista"]);
    let conflict = &combining.merged.conflicts[0];
    assert_eq!(conflict.path, PAGE);
    let side = |side: &Option<Vec<u8>>| String::from_utf8(side.clone().unwrap()).unwrap();
    assert_eq!(side(&conflict.base), "<h1>Hola</h1>");
    assert_eq!(side(&conflict.newest), "<h1>Bon dia</h1>");
    assert_eq!(side(&conflict.request), "<h1>Llista</h1>");

    let both = with(shopping_list(), PAGE, "<h1>Bon dia, llista</h1>");
    joan.tools
        .keep_own(compra, bundle(both), official(&joan, compra), Vec::new())
        .await
        .unwrap();
    assert_eq!(state(&joan, compra).await, Some(OwnState::Used));
    assert!(joan.tools.to_combine(compra).await.unwrap().is_none());
    assert_eq!(
        file_of(&joan, compra, PAGE).await,
        "<h1>Bon dia, llista</h1>"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_came_while_ones_own_was_made_is_not_undone() {
    let (marta, joan, compra) = joans_own().await;
    let made_from = official(&joan, compra);
    let style = ui!("style.css");
    let green = with(shopping_list(), style, "h1 { color: green }");
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(green))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;

    // From before it came: without what it brought.
    let mine = with(shopping_list(), PAGE, "<h1>Mercat</h1>");
    joan.tools
        .keep_own(compra, bundle(mine), made_from, Vec::new())
        .await
        .unwrap();
    assert_eq!(state(&joan, compra).await, Some(OwnState::Used));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Mercat</h1>");
    assert_eq!(file_of(&joan, compra, style).await, "h1 { color: green }");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ones_own_made_for_other_rules_waits_while_the_authors_runs() {
    let (marta, joan, compra) = joans_own().await;
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(with_quantities()))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(state(&joan, compra).await, Some(OwnState::ToAdapt));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Hola</h1>");
    // Under the new rules, as everyone.
    let payload = serde_json::json!({ "text": "pa", "quantity": 2 });
    add(&joan, compra, payload).await.unwrap();
    joan.tools.close(compra).await;

    // It is all still there for whoever adapts it, also after a version
    // more.
    let more = with(with_quantities(), "AGENTS.md", "Notes");
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(more))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    let combining = joan.tools.to_combine(compra).await.unwrap().unwrap();
    assert!(combining.merged.conflicts.is_empty());
    let files = combining.merged.files;
    assert_eq!(files.files()[PAGE], b"<h1>Llista</h1>");
    assert_eq!(files.files()["AGENTS.md"], b"Notes");

    joan.tools
        .keep_own(compra, files, official(&joan, compra), Vec::new())
        .await
        .unwrap();
    assert_eq!(state(&joan, compra).await, Some(OwnState::Used));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rules_and_the_authors_own_tool_are_nobodys_alone() {
    let (marta, joan, compra) = joans_own().await;
    let refused = joan
        .tools
        .keep_own(
            compra,
            bundle(with_quantities()),
            official(&joan, compra),
            Vec::new(),
        )
        .await;
    assert!(matches!(refused, Err(ToolsError::Refused(_))));
    assert_eq!(file_of(&joan, compra, PAGE).await, "<h1>Llista</h1>");
    let refused = marta
        .tools
        .keep_own(
            compra,
            bundle(restyled()),
            official(&marta, compra),
            Vec::new(),
        )
        .await;
    assert!(matches!(refused, Err(ToolsError::Refused(_))));
    marta.close().await;
    joan.close().await;
}
