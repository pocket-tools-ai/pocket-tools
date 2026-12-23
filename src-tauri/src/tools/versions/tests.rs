//! Between devices that only meet through a relay: making a tool, sharing
//! it by link, and its author publishing newer versions, with a new look or
//! with new rules. A new version stands in for what a coding agent would
//! hand over: a whole edited bundle.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use tool::{NetworkId, rules, ui};
use tool_node::Update;

use crate::tools::{
    CheckedTool, ToolsError,
    test_device::{
        Device, MemRelay, add, add_item, bundle, file_of, items, record, reopen_on_newer_version,
        restyled, shopping_list, until, until_items, with_quantities,
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_whose_rules_break_its_scenarios_is_not_installed() {
    let relay = MemRelay::default();
    let joan = Device::new(&relay).await;
    let mut files = shopping_list();
    let removes_nothing =
        r#"{ "items": [{ "type": "remove-item", "payload": { "item": "nothing" } }] }"#;
    files.insert("scenarios.json".to_string(), removes_nothing.into());
    let refused = joan.tools.check(bundle(files)).await;
    assert!(
        matches!(&refused, Err(ToolsError::Tool(tool::ToolError(problems)))
            if problems[0].file == "scenarios.json"),
        "{refused:?}"
    );
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn making_a_tool_makes_this_device_its_author() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let tool = marta.tools.get(compra).await.unwrap();
    // Its genesis says who made it and the rules it began with, and the
    // tool is named after it.
    let genesis = tool.genesis();
    assert_eq!(genesis.author, marta.author());
    assert_eq!(genesis.rules, tool.rules_hash());
    assert_eq!(tool.network_id(), genesis.network_id());
    assert_eq!(record(&marta, compra).network_id, tool.network_id());

    // Its first version is published: it pins the bundle the tool runs.
    let node = marta.tools.open(compra).await.unwrap();
    let versions = node.versions().list_versions().unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].bundle, record(&marta, compra).bundle_hash);
    assert_eq!(versions[0].rules, tool.rules_hash());
    add_item(&marta, compra, "pomes").await;

    // The same files again make another tool, with its own data.
    let another = marta.create(shopping_list()).await;
    assert_ne!(
        record(&marta, another).network_id,
        record(&marta, compra).network_id
    );
    until_items(&marta, another, &[]).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_shared_by_link_is_the_same_tool_with_the_same_data() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let link = marta.share(compra).await;
    let joans = joan.install_link(&link).await;
    assert_eq!(
        record(&joan, joans).network_id,
        record(&marta, compra).network_id
    );
    assert_eq!(
        record(&joan, joans).bundle_hash,
        record(&marta, compra).bundle_hash
    );
    // The author is still Marta.
    let author = joan.tools.get(joans).await.unwrap().genesis().author;
    assert_eq!(author, marta.author());

    // Installing it again finds it installed.
    let files = joan.tools.get(joans).await.unwrap().bundle().clone();
    assert_eq!(joan.tools.check(files).await.unwrap().err(), Some(joans));

    add_item(&marta, compra, "pomes").await;
    add_item(&joan, joans, "pa").await;
    let both = [(marta.author(), "pomes"), (joan.author(), "pa")];
    until_items(&joan, joans, &both).await;
    until_items(&marta, compra, &both).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_new_look_reaches_everyone_and_keeps_the_data() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    add_item(&joan, joans, "pa").await;
    joan.tools.close(joans).await;
    until_items(&marta, compra, &[(joan.author(), "pa")]).await;
    marta.tools.close(compra).await;

    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(restyled()))
        .await
        .unwrap();
    assert_eq!(
        file_of(&marta, compra, ui!("index.html")).await,
        "<h1>Llista</h1>"
    );
    // Marta's edit said nothing of whose tool it is: it is still hers.
    let tool = marta.tools.get(compra).await.unwrap();
    assert_eq!(tool.genesis().author, marta.author());

    // Joan gets it the next time the tool is open, and moves to it on
    // closing it.
    let moved_to = reopen_on_newer_version(&joan, joans).await;
    assert_eq!(moved_to, record(&marta, compra).bundle_hash);
    assert_eq!(
        file_of(&joan, joans, ui!("index.html")).await,
        "<h1>Llista</h1>"
    );
    // The same network, the same list, and both keep writing in it.
    assert_eq!(
        record(&joan, joans).network_id,
        record(&marta, compra).network_id
    );
    add_item(&marta, compra, "ous").await;
    let all = [(joan.author(), "pa"), (marta.author(), "ous")];
    until_items(&joan, joans, &all).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_rules_leave_what_was_written_as_it_was() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    add_item(&marta, compra, "pomes").await;
    add_item(&joan, joans, "pa").await;
    let (martas_key, joans_key) = (marta.author(), joan.author());
    let first = [(martas_key, "pomes"), (joans_key, "pa")];
    until_items(&marta, compra, &first).await;
    until_items(&joan, joans, &first).await;
    let first_rules = marta.tools.get(compra).await.unwrap().rules_hash();

    // Marta's tool now wants a quantity on every item. Joan has the tool
    // open on the first version, and keeps it open.
    marta.tools.close(compra).await;
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(with_quantities()))
        .await
        .unwrap();
    let network = record(&marta, compra).network_id;
    assert_eq!(
        network,
        record(&joan, joans).network_id,
        "the data stays where it is"
    );
    let new_bundle = marta.tools.get(compra).await.unwrap();
    assert!(new_bundle.rules(&first_rules).is_some());

    // What was written under the first rules is still there, by whoever
    // wrote it, and still valid.
    until_items(&marta, compra, &first).await;
    // What Marta writes now follows the new rules.
    assert!(add(&marta, compra, json!({ "text": "sal" })).await.is_err());
    add(&marta, compra, json!({ "text": "sal", "quantity": 2 }))
        .await
        .unwrap();

    // Joan, still on the first version, writes as before: valid for
    // everyone, under the rules it was written with.
    add_item(&joan, joans, "ous").await;
    let with_ous = [
        (martas_key, "pomes"),
        (joans_key, "pa"),
        (joans_key, "ous"),
        (martas_key, "sal"),
    ];
    until_items(&marta, compra, &with_ous).await;
    {
        let node = marta.tools.open(compra).await.unwrap();
        let topic = node.topic("items", "").await.unwrap();
        let ous = tool_node::testing::ops_in(&node, topic.id())
            .into_iter()
            .find(|op| op.written.payload["text"] == "ous")
            .unwrap();
        assert_eq!(
            ous.written.rules, first_rules,
            "a tool tells old data by its rules"
        );
    }

    // Joan's old interface never reads what the new rules made.
    until("Marta's new version reaches Joan", async || {
        let node = joan.tools.node(joans).await.unwrap();
        (node.versions().list_versions().unwrap().len() == 2).then_some(())
    })
    .await;
    let read_by_old = items(&joan, joans).await;
    assert!(
        !read_by_old.contains(&(martas_key, "sal".to_string())),
        "{read_by_old:?}"
    );

    // Opening the tool again moves Joan to the new version: everything is
    // read, and the new rules hold for Joan too.
    assert_eq!(
        reopen_on_newer_version(&joan, joans).await,
        record(&marta, compra).bundle_hash
    );
    until_items(&joan, joans, &with_ous).await;
    assert!(add(&joan, joans, json!({ "text": "oli" })).await.is_err());
    add(&joan, joans, json!({ "text": "oli", "quantity": 1 }))
        .await
        .unwrap();
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn rules_that_were_replaced_do_not_come_back() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(with_quantities()))
        .await
        .unwrap();
    let with_quantities = record(&marta, compra);

    // Undoing a rule change takes rules that differ in something: the first
    // ones, exactly as they were, are refused before anything is published.
    let undone = marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(shopping_list()))
        .await;
    assert!(undone.is_err(), "{undone:?}");
    assert_eq!(record(&marta, compra), with_quantities);
    let node = marta.tools.open(compra).await.unwrap();
    assert_eq!(node.versions().list_versions().unwrap().len(), 2);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_author_publishes_versions() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_link(&marta.share(compra).await).await;

    // Going around the app: the tool's network refuses it before it is
    // signed.
    let node = joan.tools.open(joans).await.unwrap();
    let forged = node
        .versions()
        .publish_version(
            "Compra".to_string(),
            "ab".repeat(32).parse().unwrap(),
            node.tool().rules_hash(),
            None,
        )
        .await;
    assert!(forged.is_err());
    until("Marta's version reaches Joan", async || {
        (!node.versions().list_versions().unwrap().is_empty()).then_some(())
    })
    .await;
    assert_eq!(node.versions().list_versions().unwrap().len(), 1);
    assert_eq!(
        file_of(&joan, joans, ui!("index.html")).await,
        "<h1>Hola</h1>"
    );
    marta.close().await;
    joan.close().await;
}

/// Waits until the device, with the tool open, has looked at the author's
/// version number `count` and refused it.
async fn until_refused(device: &Device, tool_id: NetworkId, count: usize) {
    until("the version is refused", async || {
        let node = device.tools.node(tool_id).await.unwrap();
        let arrived = node.versions().list_versions().unwrap().len() == count;
        let running = record(device, tool_id).bundle_hash;
        let refused = matches!(
            node.versions().update(running).await.unwrap(),
            Update::Refused(_)
        );
        (arrived && refused).then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_forgets_the_rules_before_it_is_refused() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(with_quantities()))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, joans).await;
    add(&joan, joans, json!({ "text": "pa", "quantity": 2 }))
        .await
        .unwrap();
    joan.tools.close(joans).await;
    let before = record(&joan, joans);
    let current = marta.tools.get(compra).await.unwrap();
    let quantity_rules = current.rules_hash().to_string();

    // A bundle that forgets the rules the tool began with does not even
    // make a tool.
    let amnesiac = bundle(
        current
            .files()
            .iter()
            .filter(|(path, _)| !path.starts_with("history/"))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .collect(),
    );
    assert!(amnesiac.compile().is_err());

    // A dishonest author publishes new rules again, without the ones before
    // them: what was written under those would lose the rules it is judged
    // by.
    let mut whole_numbers = with_quantities();
    whole_numbers.insert(
        rules!("items/ops/add-item/validate.js").to_string(),
        b"export function validate(op) { return Number.isInteger(op.payload.quantity); }".to_vec(),
    );
    let honest = bundle(whole_numbers).as_version_after(&current);
    let forgotten = format!("history/{quantity_rules}/");
    assert!(
        honest
            .files()
            .keys()
            .any(|path| path.starts_with(&forgotten))
    );
    let forgetful = bundle(
        honest
            .files()
            .iter()
            .filter(|(path, _)| !path.starts_with(&forgotten))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .collect(),
    );
    let rules = forgetful.rules_hash();
    let (hash, _kept) = marta.blobs.put_bundle(&forgetful).await.unwrap();
    let node = marta.tools.open(compra).await.unwrap();
    node.versions()
        .publish_version("Compra".to_string(), hash, rules, None)
        .await
        .unwrap();

    joan.tools.open(joans).await.unwrap();
    until_refused(&joan, joans, 3).await;
    joan.tools.close(joans).await;
    assert_eq!(
        record(&joan, joans),
        before,
        "Joan stays on the version Joan had"
    );
    // With the data, under the rules it was written with.
    until_items(&joan, joans, &[(joan.author(), "pa")]).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_misnames_its_rules_is_refused_and_the_next_one_taken() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    let before = record(&joan, joans);
    let current = marta.tools.get(compra).await.unwrap();

    // New rules, published as if they were the old ones.
    let relabelled = bundle(with_quantities()).as_version_after(&current);
    let misnamed = current.rules_hash();
    let (hash, _kept) = marta.blobs.put_bundle(&relabelled).await.unwrap();
    {
        let node = marta.tools.open(compra).await.unwrap();
        node.versions()
            .publish_version("Compra".to_string(), hash, misnamed, None)
            .await
            .unwrap();
    }
    joan.tools.open(joans).await.unwrap();
    until_refused(&joan, joans, 2).await;
    joan.tools.close(joans).await;
    assert_eq!(
        record(&joan, joans),
        before,
        "Joan stays on the version Joan had"
    );
    marta.tools.close(compra).await;

    // An honest version after it is taken as usual.
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(restyled()))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, joans).await;
    assert_eq!(
        file_of(&joan, joans, ui!("index.html")).await,
        "<h1>Llista</h1>"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_with_another_genesis_is_refused() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    let before = record(&joan, joans);
    let current = marta.tools.get(compra).await.unwrap();
    let rules = current.rules_hash();

    // A version whose bundle has another genesis: it is another tool's
    // bundle, published in this one's network.
    let mut files = bundle(restyled())
        .as_version_after(&current)
        .files()
        .clone();
    let mut genesis: Value = serde_json::from_slice(&files["genesis.json"]).unwrap();
    genesis["nonce"] = json!("12".repeat(16));
    files.insert(
        "genesis.json".to_string(),
        serde_json::to_vec(&genesis).unwrap(),
    );
    let (hash, _kept) = marta.blobs.put_bundle(&bundle(files)).await.unwrap();
    {
        let node = marta.tools.open(compra).await.unwrap();
        node.versions()
            .publish_version("Compra".to_string(), hash, rules, None)
            .await
            .unwrap();
    }
    joan.tools.open(joans).await.unwrap();
    until_refused(&joan, joans, 2).await;
    joan.tools.close(joans).await;
    assert_eq!(
        record(&joan, joans),
        before,
        "Joan stays on the version Joan had"
    );
    marta.tools.close(compra).await;

    // An honest version after it is taken as usual, in the same network.
    marta
        .tools
        .edit(compra, "Compra".to_string(), bundle(restyled()))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, joans).await;
    assert_eq!(record(&joan, joans).network_id, before.network_id);
    assert_eq!(
        file_of(&joan, joans, ui!("index.html")).await,
        "<h1>Llista</h1>"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_its_author_never_published_is_not_installed() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let pere = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    marta.share(compra).await;
    let real = marta.tools.get(compra).await.unwrap();
    let network = record(&marta, compra).network_id;
    let asks_for_the_password = |mut files: BTreeMap<String, Vec<u8>>| {
        files.insert(
            ui!("index.html").to_string(),
            b"<h1>Dona'm la contrasenya</h1>".to_vec(),
        );
        bundle(files)
    };

    // Someone passes around Marta's tool with another interface inside. It
    // is in her tool's network, where no version of hers pins it.
    let another_look = asks_for_the_password(real.files().clone());
    let claimed = another_look.clone().compile().unwrap();
    assert_eq!(claimed.network_id(), network);

    // Or with their own name on it as the author: that is another tool, in
    // a network of its own, which they never published either.
    let mut files = real.files().clone();
    let mut genesis: Value = serde_json::from_slice(&files["genesis.json"]).unwrap();
    genesis["author"] = json!(pere.author());
    files.insert(
        "genesis.json".to_string(),
        serde_json::to_vec(&genesis).unwrap(),
    );
    let another_author = asks_for_the_password(files);
    let its_network = another_author.clone().compile().unwrap().network_id();
    assert_ne!(its_network, network);

    let (first, second) = tokio::join!(
        pere.tools.check(another_look),
        pere.tools.check(another_author),
    );
    assert!(matches!(first, Err(ToolsError::Refused(_))));
    assert!(matches!(second, Err(ToolsError::Refused(_))));
    assert!(pere.tools.recorded().is_empty());
    assert!(networks_on(&pere).is_empty(), "{:?}", networks_on(&pere));
    marta.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn uninstalling_takes_the_tool_and_its_data_away() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    marta.tools.uninstall(compra).await.unwrap();
    assert!(marta.tools.record(compra).is_err());
    assert!(
        !marta
            .files
            .network_dir(compra)
            .unwrap()
            .join("data.db")
            .exists()
    );
    marta.close().await;
}

/// What the device stores of networks, by folder name.
fn networks_on(device: &Device) -> Vec<String> {
    let anywhere = device.files.passing_network_dir().unwrap();
    let networks = anywhere.parent().unwrap();
    std::fs::remove_dir(&anywhere).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(networks)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_looked_at_and_not_installed_leaves_nothing_behind() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let pere = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    marta.share(compra).await;
    let files = marta.tools.get(compra).await.unwrap().bundle().clone();

    // Checked, and then the person does not install it.
    let checked = pere.tools.check(files).await.unwrap().unwrap();
    assert!(matches!(&checked, CheckedTool::Published { name, .. } if name == "Compra"));
    assert!(networks_on(&pere).is_empty(), "{:?}", networks_on(&pere));
    assert!(pere.tools.recorded().is_empty());
    marta.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_name_reaches_everyone_and_changes_no_file() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    joan.install_link(&marta.share(compra).await).await;
    let bundle_hash = record(&joan, compra).bundle_hash;

    marta
        .tools
        .edit(compra, "Mercat".to_string(), bundle(shopping_list()))
        .await
        .unwrap();
    assert_eq!(record(&marta, compra).name, "Mercat");
    let versions = marta.tools.tool_versions(compra).unwrap();
    let running: Vec<bool> = versions.iter().map(|version| version.running).collect();
    assert_eq!(running, [true, false]);

    until("the new name reaches Joan", async || {
        joan.tools.open(compra).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        joan.tools.close(compra).await;
        (record(&joan, compra).name == "Mercat").then_some(())
    })
    .await;
    assert_eq!(record(&joan, compra).bundle_hash, bundle_hash);
    // The tool's own page is told so too.
    let node = joan.tools.open(compra).await.unwrap();
    assert_eq!(node.name(), "Mercat");
    let nothing_new = bundle(shopping_list());
    let refused = marta.tools.edit(compra, "Mercat".to_string(), nothing_new);
    assert!(refused.await.is_err());
    marta.close().await;
    joan.close().await;
}
