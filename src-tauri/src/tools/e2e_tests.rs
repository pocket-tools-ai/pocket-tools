//! End to end, between devices that only meet through a mailbox: making a
//! tool, sharing it by link, and its author publishing newer versions, with
//! a new look or with new rules. A new version stands in for what a coding
//! agent would hand over: a whole edited bundle.

use std::{collections::BTreeMap, time::Duration};

use serde_json::{Value, json};
use tool::ToolBundle;

use super::{
    ToolsError, UpdateOutcome,
    test_device::{Device, mailbox, shopping_list},
};
use crate::app_node::ToolRecord;

const PATIENCE: Duration = Duration::from_secs(60);

async fn until<T>(what: &str, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(PATIENCE, async {
        loop {
            if let Some(done) = check().await {
                return done;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting until {what}"))
}

fn record(device: &Device, tool_id: &str) -> ToolRecord {
    device.tools.record(tool_id).expect("the tool is installed")
}

/// Every `add-item` the tool's interface reads, as `(author, text)`, sorted.
/// Leaves the tool open.
async fn items(device: &Device, tool_id: &str) -> Vec<(String, String)> {
    let node = device.tools.open(tool_id).await.unwrap();
    let topic = node.topic("items", "").await.unwrap();
    let mut items: Vec<(String, String)> = node
        .store()
        .logs(&topic.id)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .filter(|op| op.op_type == "add-item")
        .map(|op| {
            (
                op.author,
                op.payload["text"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    items.sort();
    items
}

/// Writes an item, once the author's version has reached the device. Leaves
/// the tool open.
async fn add(device: &Device, tool_id: &str, payload: Value) -> Result<String, String> {
    let node = device.tools.open(tool_id).await.unwrap();
    let topic = node.topic("items", "").await.unwrap();
    until("the tool can be written to", async || {
        node.store().writing_version().unwrap().map(|_| ())
    })
    .await;
    node.publish(&topic.id, "add-item", payload)
        .await
        .map_err(|error| error.to_string())
}

async fn add_item(device: &Device, tool_id: &str, text: &str) {
    add(device, tool_id, json!({ "text": text })).await.unwrap();
}

fn sorted(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut expected: Vec<(String, String)> = expected
        .iter()
        .map(|(author, text)| (author.to_string(), text.to_string()))
        .collect();
    expected.sort();
    expected
}

/// Waits until the tool's interface reads exactly these items on the device.
/// Leaves the tool open.
async fn until_items(device: &Device, tool_id: &str, expected: &[(&str, &str)]) {
    let expected = sorted(expected);
    until("the list has what was written", async || {
        (items(device, tool_id).await == expected).then_some(())
    })
    .await;
}

fn bundle(files: BTreeMap<String, Vec<u8>>) -> ToolBundle {
    ToolBundle::new(files).unwrap()
}

/// What a coding agent would hand back after "make the title say Llista".
fn restyled(name: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = shopping_list(name);
    files.insert("index.html".to_string(), b"<h1>Llista</h1>".to_vec());
    files
}

/// What a coding agent would hand back after "items need a quantity".
fn with_quantities(name: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = shopping_list(name);
    files.insert(
        "topics/items/ops/add-item/schema.json".to_string(),
        br#"{ "type": "object", "required": ["text", "quantity"] }"#.to_vec(),
    );
    files.insert(
        "topics/items/ops/add-item/validate.js".to_string(),
        b"export function validate(op) { return op.payload.text.trim().length > 0 && op.payload.quantity > 0; }"
            .to_vec(),
    );
    files
}

async fn file_of(device: &Device, tool_id: &str, path: &str) -> String {
    let tool = device.tools.get(tool_id).await.unwrap();
    String::from_utf8(tool.files()[path].clone()).unwrap()
}

/// Opens the tool, as someone using it would, until a newer version is ready
/// for it, then closes it: it moves to the version. Gives the hash of the
/// bundle it now runs.
async fn reopen_on_newer_version(device: &Device, tool_id: &str) -> String {
    let before = record(device, tool_id).bundle_hash;
    device.tools.open(tool_id).await.unwrap();
    until("a newer version is ready", async || {
        device
            .announced
            .lock()
            .unwrap()
            .iter()
            .any(|announced| announced == tool_id)
            .then_some(())
    })
    .await;
    device.tools.close(tool_id).await;
    let after = record(device, tool_id).bundle_hash;
    assert_ne!(after, before, "the tool moved to the newer version");
    device.announced.lock().unwrap().clear();
    after
}

#[tokio::test(flavor = "multi_thread")]
async fn making_a_tool_makes_this_device_its_author() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let tool = marta.tools.get(&compra).await.unwrap();
    let identity = tool.identity().unwrap();
    assert_eq!(identity.author, marta.author());
    // The tool is named after the bundle it began as: this one.
    assert_eq!(
        identity.original_bundle_hash,
        record(&marta, &compra).bundle_hash
    );
    assert_eq!(
        record(&marta, &compra).network_id,
        tool.network_id().to_hex().to_string()
    );

    // Its first version is published: it pins the bundle the tool runs.
    let node = marta.tools.open(&compra).await.unwrap();
    let versions = node.store().versions().unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].bundle, record(&marta, &compra).bundle_hash);
    assert_eq!(versions[0].rules, tool.rules_hash().to_hex().to_string());
    add_item(&marta, &compra, "pomes").await;

    // The same files again make another tool, with its own data.
    let another = marta.create(shopping_list("Compra")).await;
    assert_ne!(
        record(&marta, &another).network_id,
        record(&marta, &compra).network_id
    );
    until_items(&marta, &another, &[]).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_shared_by_link_is_the_same_tool_with_the_same_data() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let link = marta.share(&compra).await;
    let joans = joan.install_link(&link).await;
    assert_eq!(
        record(&joan, &joans).network_id,
        record(&marta, &compra).network_id
    );
    assert_eq!(
        record(&joan, &joans).bundle_hash,
        record(&marta, &compra).bundle_hash
    );
    // The author is still Marta.
    let author = joan
        .tools
        .get(&joans)
        .await
        .unwrap()
        .identity()
        .unwrap()
        .author;
    assert_eq!(author, marta.author());

    // Installing it again finds it installed.
    let zip = joan.tools.zip(&joans).await.unwrap();
    assert_eq!(
        joan.tools.check(zip).await.unwrap().err(),
        Some(joans.clone())
    );

    add_item(&marta, &compra, "pomes").await;
    add_item(&joan, &joans, "pa").await;
    let both = [(marta.author(), "pomes"), (joan.author(), "pa")];
    let both: Vec<(&str, &str)> = both
        .iter()
        .map(|(author, text)| (author.as_str(), *text))
        .collect();
    until_items(&joan, &joans, &both).await;
    until_items(&marta, &compra, &both).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_new_look_reaches_everyone_and_keeps_the_data() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    add_item(&joan, &joans, "pa").await;
    joan.tools.close(&joans).await;
    until_items(&marta, &compra, &[(&joan.author(), "pa")]).await;

    marta
        .tools
        .publish_version(&compra, bundle(restyled("Compra")))
        .await
        .unwrap();
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    // Marta's edit said nothing of whose tool it is: it is still hers.
    let tool = marta.tools.get(&compra).await.unwrap();
    assert_eq!(tool.identity().unwrap().author, marta.author());

    // Joan gets it the next time the tool is open, and moves to it on
    // closing it.
    let moved_to = reopen_on_newer_version(&joan, &joans).await;
    assert_eq!(moved_to, record(&marta, &compra).bundle_hash);
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    // The same network, the same list, and both keep writing in it.
    assert_eq!(
        record(&joan, &joans).network_id,
        record(&marta, &compra).network_id
    );
    add_item(&marta, &compra, "ous").await;
    let all = [(joan.author(), "pa"), (marta.author(), "ous")];
    let all: Vec<(&str, &str)> = all
        .iter()
        .map(|(author, text)| (author.as_str(), *text))
        .collect();
    until_items(&joan, &joans, &all).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_rules_leave_what_was_written_as_it_was() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    add_item(&marta, &compra, "pomes").await;
    add_item(&joan, &joans, "pa").await;
    let (martas_key, joans_key) = (marta.author(), joan.author());
    let first = [(martas_key.as_str(), "pomes"), (joans_key.as_str(), "pa")];
    until_items(&marta, &compra, &first).await;
    until_items(&joan, &joans, &first).await;
    let first_rules = marta
        .tools
        .get(&compra)
        .await
        .unwrap()
        .rules_hash()
        .to_hex()
        .to_string();

    // Marta's tool now wants a quantity on every item. Joan has the tool
    // open on the first version, and keeps it open.
    marta
        .tools
        .publish_version(&compra, bundle(with_quantities("Compra")))
        .await
        .unwrap();
    let network = record(&marta, &compra).network_id;
    assert_eq!(
        network,
        record(&joan, &joans).network_id,
        "the data stays where it is"
    );
    let new_bundle = marta.tools.get(&compra).await.unwrap();
    assert_eq!(
        new_bundle.earlier_rules().collect::<Vec<_>>(),
        vec![first_rules.as_str()]
    );

    // What was written under the first rules is still there, by whoever
    // wrote it, and still valid.
    until_items(&marta, &compra, &first).await;
    // What Marta writes now follows the new rules.
    assert!(
        add(&marta, &compra, json!({ "text": "sal" }))
            .await
            .is_err()
    );
    add(&marta, &compra, json!({ "text": "sal", "quantity": 2 }))
        .await
        .unwrap();

    // Joan, still on the first version, writes as before: valid for
    // everyone, under the rules it was written with.
    add_item(&joan, &joans, "ous").await;
    let with_ous = [
        (martas_key.as_str(), "pomes"),
        (joans_key.as_str(), "pa"),
        (joans_key.as_str(), "ous"),
        (martas_key.as_str(), "sal"),
    ];
    until_items(&marta, &compra, &with_ous).await;
    {
        let node = marta.tools.open(&compra).await.unwrap();
        let topic = node.topic("items", "").await.unwrap();
        let ous = node
            .store()
            .logs(&topic.id)
            .unwrap()
            .into_iter()
            .flat_map(|log| log.ops)
            .find(|op| op.payload["text"] == "ous")
            .unwrap();
        assert_eq!(ous.rules, first_rules, "a tool tells old data by its rules");
    }

    // Joan's old interface never reads what the new rules made.
    until("a newer version is ready for Joan", async || {
        joan.announced
            .lock()
            .unwrap()
            .contains(&joans)
            .then_some(())
    })
    .await;
    let read_by_old = items(&joan, &joans).await;
    assert!(
        !read_by_old.contains(&(martas_key.clone(), "sal".to_string())),
        "{read_by_old:?}"
    );

    // Closing the tool moves Joan to the new version: everything is read,
    // and the new rules hold for Joan too.
    joan.tools.close(&joans).await;
    assert_eq!(
        record(&joan, &joans).bundle_hash,
        record(&marta, &compra).bundle_hash
    );
    until_items(&joan, &joans, &with_ous).await;
    assert!(add(&joan, &joans, json!({ "text": "oli" })).await.is_err());
    add(&joan, &joans, json!({ "text": "oli", "quantity": 1 }))
        .await
        .unwrap();
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn rules_that_were_replaced_do_not_come_back() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    marta
        .tools
        .publish_version(&compra, bundle(with_quantities("Compra")))
        .await
        .unwrap();
    let with_quantities = record(&marta, &compra);

    // Undoing a rule change takes rules that differ in something: the first
    // ones, exactly as they were, are refused before anything is published.
    let undone = marta
        .tools
        .publish_version(&compra, bundle(shopping_list("Compra")))
        .await;
    assert!(undone.is_err(), "{undone:?}");
    assert_eq!(record(&marta, &compra), with_quantities);
    let node = marta.tools.open(&compra).await.unwrap();
    assert_eq!(node.store().versions().unwrap().len(), 2);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_author_publishes_versions() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;

    let refused = joan
        .tools
        .publish_version(&joans, bundle(restyled("Compra")))
        .await;
    assert!(
        matches!(refused, Err(ToolsError::Refused(_))),
        "{refused:?}"
    );
    // Going around the app: the tool's network refuses it before it is
    // signed.
    let node = joan.tools.open(&joans).await.unwrap();
    let forged = node
        .publish_version(&"ab".repeat(32), &"cd".repeat(32))
        .await;
    assert!(forged.is_err());
    assert_eq!(file_of(&joan, &joans, "index.html").await, "<h1>Hola</h1>");
    marta.close().await;
    joan.close().await;
}

/// Waits until the device, with the tool open, has looked at the author's
/// version number `count` and refused it.
async fn until_refused(device: &Device, tool_id: &str, count: usize) {
    until("the version is refused", async || {
        let node = device.tools.node(tool_id).await.unwrap();
        let arrived = node.store().versions().unwrap().len() == count;
        let refused = matches!(
            device.tools.check_for_update(tool_id).await.unwrap(),
            UpdateOutcome::Refused(_)
        );
        (arrived && refused).then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_forgets_the_rules_before_it_is_refused() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    add_item(&joan, &joans, "pa").await;
    let before = record(&joan, &joans);
    let current = marta.tools.get(&compra).await.unwrap();

    // A dishonest author publishes new rules without the ones before them:
    // what was written so far would lose the rules it is judged by.
    let honest = bundle(with_quantities("Compra"))
        .as_version_after(&current)
        .unwrap();
    let forgetful = bundle(
        honest
            .files()
            .iter()
            .filter(|(path, _)| !path.starts_with("history/"))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .collect(),
    );
    let rules = forgetful
        .clone()
        .compile()
        .unwrap()
        .rules_hash()
        .to_hex()
        .to_string();
    let hash = marta
        .sharing
        .share(forgetful.to_zip().unwrap())
        .await
        .unwrap();
    let node = marta.tools.open(&compra).await.unwrap();
    node.publish_version(&hash, &rules).await.unwrap();

    until_refused(&joan, &joans, 2).await;
    joan.tools.close(&joans).await;
    assert_eq!(
        record(&joan, &joans),
        before,
        "Joan stays on the version Joan had"
    );
    // With the data, under the rules it was written with.
    until_items(&joan, &joans, &[(&joan.author(), "pa")]).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_misnames_its_rules_is_refused_and_the_next_one_taken() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    let before = record(&joan, &joans);
    let current = marta.tools.get(&compra).await.unwrap();
    let old_rules = current.rules_hash().to_hex().to_string();

    // New rules, published as if they were the old ones.
    let relabelled = bundle(with_quantities("Compra"))
        .as_version_after(&current)
        .unwrap();
    let hash = marta
        .sharing
        .share(relabelled.to_zip().unwrap())
        .await
        .unwrap();
    {
        let node = marta.tools.open(&compra).await.unwrap();
        node.publish_version(&hash, &old_rules).await.unwrap();
    }
    joan.tools.open(&joans).await.unwrap();
    until_refused(&joan, &joans, 2).await;
    joan.tools.close(&joans).await;
    assert_eq!(
        record(&joan, &joans),
        before,
        "Joan stays on the version Joan had"
    );
    marta.tools.close(&compra).await;

    // An honest version after it is taken as usual.
    marta
        .tools
        .publish_version(&compra, bundle(restyled("Compra")))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, &joans).await;
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_names_another_original_bundle_is_refused() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    let before = record(&joan, &joans);
    let current = marta.tools.get(&compra).await.unwrap();
    let rules = current.rules_hash().to_hex().to_string();

    // A version whose bundle says the tool began as something else: it is
    // another tool's bundle, published in this one's network.
    let mut files = bundle(restyled("Compra"))
        .as_version_after(&current)
        .unwrap()
        .files()
        .clone();
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    assert_eq!(
        manifest["originalBundleHash"],
        json!(record(&marta, &compra).bundle_hash)
    );
    manifest["originalBundleHash"] = json!("12".repeat(32));
    files.insert(
        "manifest.json".to_string(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    let hash = marta
        .sharing
        .share(bundle(files).to_zip().unwrap())
        .await
        .unwrap();
    {
        let node = marta.tools.open(&compra).await.unwrap();
        node.publish_version(&hash, &rules).await.unwrap();
    }
    joan.tools.open(&joans).await.unwrap();
    until_refused(&joan, &joans, 2).await;
    joan.tools.close(&joans).await;
    assert_eq!(
        record(&joan, &joans),
        before,
        "Joan stays on the version Joan had"
    );
    marta.tools.close(&compra).await;

    // An honest version after it is taken as usual, in the same network.
    marta
        .tools
        .publish_version(&compra, bundle(restyled("Compra")))
        .await
        .unwrap();
    reopen_on_newer_version(&joan, &joans).await;
    assert_eq!(record(&joan, &joans).network_id, before.network_id);
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_its_author_never_published_is_not_installed() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let pere = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    marta.share(&compra).await;
    let real = marta.tools.get(&compra).await.unwrap();
    let network = record(&marta, &compra).network_id;
    let asks_for_the_password = |mut files: BTreeMap<String, Vec<u8>>| {
        files.insert(
            "index.html".to_string(),
            b"<h1>Dona'm la contrasenya</h1>".to_vec(),
        );
        bundle(files)
    };

    // Someone passes around Marta's tool with another interface inside, as
    // if it were the bundle the tool began as. It is another tool, in a
    // network of its own where Marta published nothing.
    let another_beginning = asks_for_the_password(real.files().clone());
    let its_network = another_beginning
        .clone()
        .compile()
        .unwrap()
        .network_id()
        .to_hex()
        .to_string();
    assert_ne!(its_network, network);

    // Or as if it were a later version of Marta's tool: it is in Marta's
    // network, where no version of hers pins it.
    let a_later_version = asks_for_the_password(
        bundle(real.files().clone())
            .as_version_after(&real)
            .unwrap()
            .files()
            .clone(),
    );
    let claimed = a_later_version.clone().compile().unwrap();
    assert_eq!(claimed.network_id().to_hex().to_string(), network);

    let (first, second) = tokio::join!(
        pere.tools.check(another_beginning.to_zip().unwrap()),
        pere.tools.check(a_later_version.to_zip().unwrap()),
    );
    assert!(matches!(first, Err(ToolsError::Refused(_))));
    assert!(matches!(second, Err(ToolsError::Refused(_))));
    assert!(pere.tools.recorded().is_empty());
    for joined in [&network, &its_network] {
        assert!(
            !pere
                .files
                .network_dir(joined)
                .unwrap()
                .join("data.db")
                .exists()
        );
    }
    marta.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn uninstalling_takes_the_tool_and_its_data_away() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, &compra, "pomes").await;
    marta.tools.close(&compra).await;
    let network = record(&marta, &compra).network_id;
    marta.tools.uninstall(&compra).await.unwrap();
    assert!(marta.tools.record(&compra).is_none());
    assert!(
        !marta
            .files
            .network_dir(&network)
            .unwrap()
            .join("data.db")
            .exists()
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_looked_at_and_not_installed_leaves_nothing_behind() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let pere = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    marta.share(&compra).await;
    let network = record(&marta, &compra).network_id;
    let zip = marta.tools.zip(&compra).await.unwrap();

    let checked = pere.tools.check(zip).await.unwrap().unwrap();
    assert!(
        pere.files
            .network_dir(&network)
            .unwrap()
            .join("data.db")
            .exists()
    );
    pere.tools.discard(checked).await.unwrap();
    assert!(
        !pere
            .files
            .network_dir(&network)
            .unwrap()
            .join("data.db")
            .exists()
    );
    assert!(pere.tools.recorded().is_empty());
    marta.close().await;
    pere.close().await;
}
