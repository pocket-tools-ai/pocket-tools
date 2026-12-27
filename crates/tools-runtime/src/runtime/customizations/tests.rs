//! Between a tool's author and someone who customized it: the customization runs
//! at once and only on their device, and follows the author's versions as far as
//! it can.

use serde_json::json;
use tool::{ToolId, testing::TestTool};
use tool_store::RequestState;

use super::CustomizationState;
use crate::{
    RequestWording, ToolsChange, ToolsRuntimeError,
    testing::{
        Device, MemRelay, add_item, page_of, record, reopen_on_newer_version, restyled,
        shopping_list, try_add_item, until, until_items, with_quantities,
    },
};

fn wording(summary: &str) -> RequestWording {
    RequestWording {
        title: "Llista".to_string(),
        summary: summary.to_string(),
    }
}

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

/// As an editor begun now would begin from it.
async fn running_bundle(device: &Device, tool_id: ToolId) -> tool::BundleHash {
    let running = device.tools.compiled_tool(tool_id).await.unwrap();
    running.bundle().hash()
}

/// An edit of what runs.
async fn customize(device: &Device, tool_id: ToolId, files: TestTool) {
    let made_on = authors_version(device, tool_id);
    let edited_from = running_bundle(device, tool_id).await;
    let customizing = device
        .tools
        .customize(tool_id, files.bundle(), made_on, edited_from);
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

/// An edit of the author's version, and so of none of the customization.
async fn propose(device: &Device, tool_id: ToolId, files: TestTool) -> tool::OpHash {
    let edited_from = authors_version(device, tool_id);
    let proposing = device.tools.create_change_request(
        tool_id,
        files.bundle(),
        wording("Llista."),
        edited_from,
    );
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
    let merged = joan
        .tools
        .customize(compra, both.bundle(), made_on, merging.customization_bundle);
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
    let customizing = joan
        .tools
        .customize(compra, mine.bundle(), made_on, made_on);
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
    joan.tools
        .customize(compra, files, made_on, merging.customization_bundle)
        .await
        .unwrap();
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
        .customize(compra, with_quantities().bundle(), made_on, made_on)
        .await;
    assert!(matches!(refused, Err(ToolsRuntimeError::Refused(_))));
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    let made_on = authors_version(&marta, compra);
    let refused = marta
        .tools
        .customize(compra, restyled().bundle(), made_on, made_on)
        .await;
    assert!(matches!(refused, Err(ToolsRuntimeError::Refused(_))));
    marta.close().await;
    joan.close().await;
}

async fn customize_and_propose(device: &Device, tool_id: ToolId, files: TestTool) -> tool::OpHash {
    let made_on = authors_version(device, tool_id);
    let edited_from = running_bundle(device, tool_id).await;
    let proposing = device.tools.customize_and_propose(
        tool_id,
        files.clone().bundle(),
        made_on,
        edited_from,
        files.bundle(),
        wording("Llista."),
    );
    proposing.await.unwrap()
}

async fn my_requests(device: &Device, tool_id: ToolId) -> Vec<(tool::OpHash, RequestState)> {
    let mine = device.tools.my_change_requests(tool_id).await.unwrap();
    let mut mine: Vec<_> = mine.iter().map(|it| (it.hash, it.state)).collect();
    mine.sort_by_key(|(hash, _)| *hash);
    mine
}

fn sorted<T: Ord>(mut all: Vec<T>) -> Vec<T> {
    all.sort();
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_from_a_customization_replaces_only_those_it_proposed_before() {
    let (marta, joan, compra) = joans_customization().await;
    let first = customize_and_propose(&joan, compra, restyled()).await;
    // Of the author's version, and so none of the customization's.
    let apart = propose(&joan, compra, shopping_list().file("AGENTS.md", "Notes")).await;
    let both = sorted(vec![first, apart]).into_iter();
    let both: Vec<_> = both.map(|it| (it, RequestState::Waiting)).collect();
    assert_eq!(my_requests(&joan, compra).await, both);
    let green = restyled().ui("style.css", "h1 { color: green }");
    let second = customize_and_propose(&joan, compra, green).await;
    let waiting = |all: Vec<tool::OpHash>| {
        let all = sorted(all).into_iter();
        all.map(|it| (it, RequestState::Waiting))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        my_requests(&joan, compra).await,
        waiting(vec![apart, second])
    );
    let to_answer = until("Marta has only those to answer", async || {
        open_until_versions_arrive(&marta, compra).await;
        let to_answer = marta.tools.change_requests_to_answer(compra).await.unwrap();
        let to_answer = sorted(to_answer.iter().map(|it| it.hash).collect::<Vec<_>>());
        (to_answer == sorted(vec![apart, second])).then_some(to_answer)
    })
    .await;
    assert!(!to_answer.contains(&first));

    // Gone back to the original, the next customization replaces none of them.
    joan.tools.remove_customization(compra).await.unwrap();
    let third = customize_and_propose(&joan, compra, restyled()).await;
    assert_eq!(
        my_requests(&joan, compra).await,
        waiting(vec![apart, second, third])
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_is_proposed_with_it_or_not_at_all() {
    let (marta, joan, compra) = joans_customization().await;
    let made_on = authors_version(&joan, compra);
    let long = RequestWording {
        title: "à".repeat(tool_store::MAX_TITLE_CHARS + 10),
        summary: "à".repeat(tool_store::MAX_SUMMARY_CHARS + 10),
    };
    let refused = joan.tools.customize_and_propose(
        compra,
        with_quantities().bundle(),
        made_on,
        made_on,
        with_quantities().bundle(),
        long.clone(),
    );
    assert!(matches!(refused.await, Err(ToolsRuntimeError::Refused(_))));
    assert!(my_requests(&joan, compra).await.is_empty());
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");

    // What the model wrote is cut to what a request can say.
    let green = restyled().ui("style.css", "h1 { color: green }");
    let proposing = joan.tools.customize_and_propose(
        compra,
        green.clone().bundle(),
        made_on,
        made_on,
        green.bundle(),
        long,
    );
    proposing.await.unwrap();
    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    assert_eq!(mine[0].title, "à".repeat(tool_store::MAX_TITLE_CHARS));
    assert_eq!(mine[0].summary, "à".repeat(tool_store::MAX_SUMMARY_CHARS));
    assert_eq!(style_of(&joan, compra).await, "h1 { color: green }");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_merged_into_the_authors_version_takes_back_what_it_proposed() {
    let (marta, joan, compra) = joans_customization().await;
    customize_and_propose(&joan, compra, restyled()).await;
    let removing = joan
        .tools
        .remove_customization_withdrawing_its_proposals(compra);
    removing.await.unwrap();
    assert_eq!(state(&joan, compra).await, None);
    assert!(my_requests(&joan, compra).await.is_empty());
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_accepted_with_changes_leaves_of_the_customization_what_came_after() {
    let (marta, joan, compra) = joans_customization().await;
    let proposed = customize_and_propose(&joan, compra, restyled()).await;
    let green = restyled().ui("style.css", "h1 { color: green }");
    customize(&joan, compra, green).await;
    until("the request reaches Marta", async || {
        open_until_versions_arrive(&marta, compra).await;
        let bundles = marta.tools.change_request_bundles(compra, proposed).await;
        bundles.ok()
    })
    .await;
    // She changes the very file it changed.
    let changed = shopping_list().ui("index.html", "<h1>Llista!</h1>");
    let accepting = marta
        .tools
        .accept_change_request(compra, proposed, changed.bundle());
    accepting.await.unwrap();

    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista!</h1>");
    assert_eq!(style_of(&joan, compra).await, "h1 { color: green }");
    marta.close().await;
    joan.close().await;
}

/// Brought to the author's newest version as another of the person's devices
/// would, which leaves the customization to this one.
async fn record_moved_by_another_device(device: &Device, tool_id: ToolId) {
    let before = authors_version(device, tool_id);
    let newest = until("the newest version arrives", async || {
        let tool = device.tools.compiled_tool(tool_id).await.unwrap();
        let checking = device.tools.with_node(tool, async |node| {
            node.versions().check_newest_version(before).await.unwrap()
        });
        match checking.await.unwrap() {
            tool_node::NewestVersionCheck::Ready { bundle, .. } => Some(bundle),
            _ => {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                None
            }
        }
    })
    .await;
    let moved = crate::personal_space::ToolRecord {
        tool_id,
        bundle_hash: newest,
    };
    let installed = crate::personal_space::PersonalOp::ToolInstalled(moved);
    device
        .tools
        .personal_space
        .publish(installed)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_another_device_left_behind_is_brought_along_here() {
    let (marta, joan, compra) = joans_customization().await;
    let green = shopping_list().ui("style.css", "h1 { color: green }");
    let publishing = marta.tools.publish_new_version(compra, green.bundle());
    publishing.await.unwrap();
    record_moved_by_another_device(&joan, compra).await;

    until("it is brought along by itself", async || {
        let applied = state(&joan, compra).await == Some(CustomizationState::Applied);
        applied.then_some(())
    })
    .await;
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    assert_eq!(style_of(&joan, compra).await, "h1 { color: green }");
    let brought_along = joan.tools.bring_customization_along(compra).await;
    assert_eq!(brought_along.unwrap(), Some(CustomizationState::Applied));
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_another_device_does_to_a_customization_runs_here_too() {
    let (marta, joan, compra) = joans_customization().await;
    let authors = joan.tools.compiled_authors_version(compra).await.unwrap();
    assert_eq!(authors.bundle().hash(), authors_version(&joan, compra));
    let node = joan.tools.open(compra).await.unwrap();
    assert_eq!(
        node.tool().ui_file("index.html").unwrap(),
        b"<h1>Llista</h1>"
    );

    let removed = crate::personal_space::PersonalOp::CustomizationRemoved { tool_id: compra };
    joan.tools.personal_space.publish(removed).await.unwrap();
    until("the author's version runs", async || {
        let node = joan.tools.node_of_open_tool(compra).await.unwrap();
        (node.tool().ui_file("index.html").unwrap() == b"<h1>Hola</h1>").then_some(())
    })
    .await;
    assert_eq!(page_of(&joan, compra).await, "<h1>Hola</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_whose_files_are_on_another_device_runs_there_only() {
    let (marta, joan, compra) = joans_customization().await;
    assert!(
        !joan
            .tools
            .has_customization_from_another_device(compra)
            .await
    );
    let elsewhere = crate::personal_space::Customization {
        bundle: "e".repeat(64).parse().unwrap(),
        made_on: authors_version(&joan, compra),
        rules: joan.tools.compiled_tool(compra).await.unwrap().rules_hash(),
        proposals: Vec::new(),
    };
    let customized = crate::personal_space::PersonalOp::Customized {
        tool_id: compra,
        customization: elsewhere,
    };
    joan.tools.personal_space.publish(customized).await.unwrap();
    assert!(
        joan.tools
            .has_customization_from_another_device(compra)
            .await
    );
    assert_eq!(state(&joan, compra).await, None);
    until("the author's version runs", async || {
        (page_of(&joan, compra).await == "<h1>Hola</h1>").then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_that_cannot_be_sent_leaves_the_customization_as_it_was() {
    let (marta, joan, compra) = joans_customization().await;
    let broken = shopping_list().validate(
        "items",
        "add-item",
        "export function validate(op { return true; }",
    );
    let green = restyled().ui("style.css", "h1 { color: green }");
    for before in [Some(CustomizationState::Applied), None] {
        let made_on = authors_version(&joan, compra);
        let edited_from = running_bundle(&joan, compra).await;
        let proposing = joan.tools.customize_and_propose(
            compra,
            green.clone().bundle(),
            made_on,
            edited_from,
            broken.clone().bundle(),
            wording("Verd."),
        );
        assert!(proposing.await.is_err());
        assert_eq!(state(&joan, compra).await, before);
        assert!(
            joan.tools
                .compiled_tool(compra)
                .await
                .unwrap()
                .ui_file("style.css")
                .is_none()
        );
        assert!(my_requests(&joan, compra).await.is_empty());
        joan.tools.remove_customization(compra).await.unwrap();
    }
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_saved_once_a_proposal_was_accepted_is_brought_along_from_the_merge() {
    let (marta, joan, compra) = joans_customization().await;
    let proposed = customize_and_propose(&joan, compra, restyled()).await;
    customize(
        &joan,
        compra,
        restyled().ui("style.css", "h1 { color: green }"),
    )
    .await;
    until("the request reaches Marta", async || {
        open_until_versions_arrive(&marta, compra).await;
        let bundles = marta.tools.change_request_bundles(compra, proposed).await;
        bundles.ok()
    })
    .await;
    // She changes its title, and the style Joan changed since.
    let blue = shopping_list().ui("style.css", "h1 { color: blue }");
    let changed = blue.clone().ui("index.html", "<h1>Llista!</h1>");
    let accepting = marta
        .tools
        .accept_change_request(compra, proposed, changed.bundle());
    accepting.await.unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Diverged)
    );
    let merging = joan.tools.customization_to_merge(compra).await.unwrap();
    let merging = merging.expect("it diverged");
    let merged = shopping_list()
        .ui("index.html", "<h1>Llista!</h1>")
        .ui("style.css", "h1 { color: green }");
    let made_on = merging.authors_version.bundle().hash();
    let saving = joan.tools.customize(
        compra,
        merged.bundle(),
        made_on,
        merging.customization_bundle,
    );
    saving.await.unwrap();
    let customization = joan.tools.customization(compra).unwrap();
    assert!(customization.proposals.is_empty());

    // Only Marta changed the title since the merge.
    let retitled = blue.ui("index.html", "<h1>Llista!!</h1>");
    let publishing = marta.tools.publish_new_version(compra, retitled.bundle());
    publishing.await.unwrap();
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(
        state(&joan, compra).await,
        Some(CustomizationState::Applied)
    );
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista!!</h1>");
    assert_eq!(style_of(&joan, compra).await, "h1 { color: green }");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customization_made_where_its_files_never_came_replaces_none_of_its_proposals() {
    let (marta, joan, compra) = joans_customization().await;
    let first = customize_and_propose(&joan, compra, restyled()).await;
    // As another of Joan's devices, which made none of it, has it.
    let elsewhere = crate::personal_space::Customization {
        bundle: "e".repeat(64).parse().unwrap(),
        ..joan.tools.customization(compra).unwrap()
    };
    let customized = crate::personal_space::PersonalOp::Customized {
        tool_id: compra,
        customization: elsewhere,
    };
    joan.tools.personal_space.publish(customized).await.unwrap();

    // There the editor begins from the author's version.
    let made_on = authors_version(&joan, compra);
    let green = shopping_list().ui("style.css", "h1 { color: green }");
    let customizing = joan
        .tools
        .customize(compra, green.clone().bundle(), made_on, made_on);
    customizing.await.unwrap();
    let customization = joan.tools.customization(compra).unwrap();
    assert!(customization.proposals.is_empty());
    let second =
        customize_and_propose(&joan, compra, green.ui("index.html", "<h1>Verd</h1>")).await;
    let both = sorted(vec![first, second]).into_iter();
    let both: Vec<_> = both.map(|it| (it, RequestState::Waiting)).collect();
    assert_eq!(my_requests(&joan, compra).await, both);
    marta.close().await;
    joan.close().await;
}

/// Joan proposed his customization, and Marta accepted it, changing it: his
/// device knows, while it is still on the version before.
async fn joans_proposal_known_accepted() -> (Device, Device, ToolId, tool::OpHash) {
    let (marta, joan, compra) = joans_customization().await;
    let v1 = authors_version(&joan, compra);
    let proposed = customize_and_propose(&joan, compra, restyled()).await;
    until("the request reaches Marta", async || {
        open_until_versions_arrive(&marta, compra).await;
        let bundles = marta.tools.change_request_bundles(compra, proposed).await;
        bundles.ok()
    })
    .await;
    // She changes the very file it changed.
    let changed = shopping_list().ui("index.html", "<h1>Llista!</h1>");
    let accepting = marta
        .tools
        .accept_change_request(compra, proposed, changed.bundle());
    accepting.await.unwrap();
    until("Joan's device knows it was accepted", async || {
        let tool = joan.tools.compiled_tool(compra).await.unwrap();
        let refreshing = joan.tools.with_node(tool, async |node| {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            joan.tools.refresh_known_versions(node).await.unwrap();
        });
        refreshing.await.unwrap();
        let accepted = (proposed, RequestState::Accepted);
        my_requests(&joan, compra)
            .await
            .contains(&accepted)
            .then_some(())
    })
    .await;
    assert_eq!(authors_version(&joan, compra), v1);
    (marta, joan, compra, proposed)
}

async fn applied_on_the_accepted_version(joan: &Device, compra: ToolId) {
    reopen_on_newer_version(joan, compra).await;
    assert_eq!(state(joan, compra).await, Some(CustomizationState::Applied));
    assert_eq!(page_of(joan, compra).await, "<h1>Llista!</h1>");
    assert_eq!(style_of(joan, compra).await, "h1 { color: green }");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_accepted_proposal_known_before_the_tool_moves_is_still_what_it_is_brought_along_from() {
    let (marta, joan, compra, proposed) = joans_proposal_known_accepted().await;
    let green = restyled().ui("style.css", "h1 { color: green }");
    customize(&joan, compra, green).await;
    let customization = joan.tools.customization(compra).unwrap();
    assert_eq!(customization.proposals, vec![proposed]);

    applied_on_the_accepted_version(&joan, compra).await;
    let customization = joan.tools.customization(compra).unwrap();
    assert!(customization.proposals.is_empty());
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_after_one_known_accepted_keeps_that_one_until_the_tool_moves() {
    let (marta, joan, compra, proposed) = joans_proposal_known_accepted().await;
    let green = restyled().ui("style.css", "h1 { color: green }");
    let second = customize_and_propose(&joan, compra, green).await;
    let customization = joan.tools.customization(compra).unwrap();
    assert_eq!(customization.proposals, vec![proposed, second]);

    applied_on_the_accepted_version(&joan, compra).await;
    let customization = joan.tools.customization(compra).unwrap();
    assert_eq!(customization.proposals, vec![second]);
    marta.close().await;
    joan.close().await;
}
