//! End to end, between devices that only meet through a mailbox: sharing a
//! tool by link, editing it as its owner and as anyone else, change
//! requests, updates, and versions that change the rules and carry the data
//! over. Edits stand in for what a coding agent would hand over: a whole
//! edited bundle.

use std::{collections::BTreeMap, time::Duration};

use serde_json::{Value, json};
use tool_registry::{Migration, Version};

use super::{
    EditOutcome,
    test_device::{Device, compile, mailbox, shopping_list},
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

/// The texts of every `add-item` in the tool's list, as `(author, text)`
/// with the author a migration kept, sorted.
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
                op.effective_author().to_string(),
                op.payload["text"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    items.sort();
    items
}

async fn add_item(device: &Device, tool_id: &str, text: &str) -> String {
    let node = device.tools.open(tool_id).await.unwrap();
    let topic = node.topic("items", "").await.unwrap();
    node.publish(&topic.id, "add-item", json!({ "text": text }))
        .await
        .unwrap()
}

/// Waits until `device` has exactly `expected` in the tool's list, opening
/// it to look and closing it after, so updates can land in between.
async fn until_items(device: &Device, tool_id: &str, expected: &[(&str, &str)]) {
    let mut expected: Vec<(String, String)> = expected
        .iter()
        .map(|(author, text)| (author.to_string(), text.to_string()))
        .collect();
    expected.sort();
    until("the list has what was written", async || {
        let found = items(device, tool_id).await;
        device.tools.close(tool_id).await;
        (found == expected).then_some(())
    })
    .await;
}

async fn until_version(device: &Device, tool_id: &str, version: &str) {
    until("the device runs the version", async || {
        let record = record(device, tool_id);
        (record.version == version).then_some(())
    })
    .await;
}

fn bundle(files: BTreeMap<String, Vec<u8>>) -> tool::ToolBundle {
    tool::ToolBundle::new(files).unwrap()
}

/// What a coding agent would hand back after "make the title say Llista".
fn restyled(name: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = shopping_list(name);
    files.insert("index.html".to_string(), b"<h1>Llista</h1>".to_vec());
    files
}

/// What a coding agent would hand back after "items need a quantity":
/// new rules, and a migrate.js that carries the old items over with one.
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
    files.insert(
        "migrate.js".to_string(),
        br#"export function migrate(op, ctx) {
            if (op.type === 'add-item') return { type: 'add-item', payload: { text: op.payload.text, quantity: 1 } };
            return { type: op.type, payload: op.payload };
        }"#
        .to_vec(),
    );
    files
}

async fn file_of(device: &Device, tool_id: &str, path: &str) -> String {
    let tool = device.tools.get(tool_id).await.unwrap();
    String::from_utf8(tool.files()[path].clone()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_shared_by_link_is_the_same_tool_with_the_same_data() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;

    let compra = marta.create(shopping_list("Compra")).await;
    let link = marta.tools.share_link(&compra).await.unwrap();
    let joans = joan.install_link(&link).await;
    assert_eq!(
        record(&joan, &joans).tool_key,
        record(&marta, &compra).tool_key
    );
    assert_eq!(
        record(&joan, &joans).network_id,
        record(&marta, &compra).network_id
    );
    // Installing again finds it installed.
    let key = crate::links::key_in(&link).unwrap();
    assert_eq!(
        joan.tools.check_link(&key).await.unwrap().err(),
        Some(joans.clone())
    );

    add_item(&marta, &compra, "pomes").await;
    until_items(&joan, &joans, &[(&marta.author(), "pomes")]).await;

    // The same files installed again make another tool, with its own data.
    let another = marta.create(shopping_list("Compra")).await;
    assert_ne!(
        record(&marta, &another).network_id,
        record(&marta, &compra).network_id
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owners_new_look_reaches_everyone_and_keeps_the_data() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    add_item(&joan, &joans, "pa").await;
    joan.tools.close(&joans).await;
    until_items(&marta, &compra, &[(&joan.author(), "pa")]).await;

    let EditOutcome::Published { version } = marta
        .tools
        .edit(&compra, bundle(restyled("Compra")), "Títol nou")
        .await
        .unwrap()
    else {
        panic!("the owner's edit is published");
    };
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );

    until_version(&joan, &joans, &version).await;
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    // Only the look changed: the same network, the same list.
    until_items(&joan, &joans, &[(&joan.author(), "pa")]).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_edit_runs_for_them_and_reaches_the_owner_as_a_change_request() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;

    let outcome = joan
        .tools
        .edit(&joans, bundle(restyled("Compra")), "Posa Llista de títol")
        .await
        .unwrap();
    assert!(
        matches!(outcome, EditOutcome::Requested { applied: true, .. }),
        "{outcome:?}"
    );
    // Joan runs it straight away, still on the same data.
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    assert!(record(&joan, &joans).local_edit);
    assert_eq!(
        record(&joan, &joans).network_id,
        record(&marta, &compra).network_id
    );
    // Nobody else's tool changes.
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );
    // Only the owner sees change requests.
    assert!(joan.tools.change_requests(&joans).await.unwrap().is_empty());

    let requests = until("the change request reaches the owner", async || {
        let requests = marta.tools.change_requests(&compra).await.unwrap();
        (!requests.is_empty()).then_some(requests)
    })
    .await;
    assert_eq!(requests[0].summary, "Posa Llista de títol");
    assert_eq!(requests[0].author, joan.author());
    assert!(!requests[0].changes_rules);
    assert_eq!(
        marta
            .tools
            .status(&compra)
            .await
            .unwrap()
            .open_change_requests,
        1
    );

    let version = marta
        .tools
        .accept(&compra, &requests[0].hash)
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

    until_version(&joan, &joans, &version).await;
    assert!(!record(&joan, &joans).local_edit);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_edit_of_the_rules_waits_for_the_owner() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    let before = record(&joan, &joans);

    let outcome = joan
        .tools
        .edit(&joans, bundle(with_quantities("Compra")), "Quantitats")
        .await
        .unwrap();
    assert!(
        matches!(outcome, EditOutcome::Requested { applied: false, .. }),
        "{outcome:?}"
    );
    // Running it would cut Joan off from everyone's data: Joan stays put.
    assert_eq!(record(&joan, &joans), before);
    let requests = until("the change request reaches the owner", async || {
        let requests = marta.tools.change_requests(&compra).await.unwrap();
        (!requests.is_empty()).then_some(requests)
    })
    .await;
    assert!(requests[0].changes_rules);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_rules_carry_the_data_over_and_hand_back_what_came_too_late() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    add_item(&marta, &compra, "pomes").await;
    let pa = add_item(&joan, &joans, "pa").await;
    // Removing an item refers to it by its hash in the old network.
    {
        let node = joan.tools.open(&joans).await.unwrap();
        let topic = node.topic("items", "").await.unwrap();
        node.publish(&topic.id, "remove-item", json!({ "item": pa }))
            .await
            .unwrap();
    }
    until_items(
        &marta,
        &compra,
        &[(&marta.author(), "pomes"), (&joan.author(), "pa")],
    )
    .await;
    // Joan keeps the tool open, so the new version waits for Joan to close it.
    add_item(&joan, &joans, "ous").await;
    let old_network = record(&joan, &joans).network_id;

    // Marta may not have Joan's last item yet; whatever she has is migrated.
    let EditOutcome::Published { version } = marta
        .tools
        .edit(&compra, bundle(with_quantities("Compra")), "Quantitats")
        .await
        .unwrap()
    else {
        panic!("the owner's edit is published");
    };
    let new_network = record(&marta, &compra).network_id;
    assert_ne!(new_network, old_network);

    // Written in the old network after the version: too late to be migrated.
    add_item(&joan, &joans, "llet").await;
    until("Joan has the new version's topic", async || {
        let key = record(&joan, &joans).tool_key.parse().unwrap();
        let state = joan.registry.state(&key).await.unwrap();
        (state.latest_version().map(|v| v.hash.as_str()) == Some(version.as_str())).then_some(())
    })
    .await;
    joan.tools.close(&joans).await;
    until_version(&joan, &joans, &version).await;
    assert_eq!(record(&joan, &joans).network_id, new_network);

    // What Marta carried over, with who wrote it, on both devices.
    let marta_items = items(&marta, &compra).await;
    marta.tools.close(&compra).await;
    assert!(marta_items.contains(&(marta.author(), "pomes".to_string())));
    assert!(marta_items.contains(&(joan.author(), "pa".to_string())));
    // Joan checked the migration on Joan's own device; the migrated
    // operations themselves arrive from Marta.
    until("Joan has what Marta carried over", async || {
        let joan_items = items(&joan, &joans).await;
        joan.tools.close(&joans).await;
        (joan_items == marta_items).then_some(())
    })
    .await;
    // The removal still finds the item it removes, by its old hash.
    let removals = until("Joan has the carried-over removal", async || {
        let node = joan.tools.open(&joans).await.unwrap();
        let topic = node.topic("items", "").await.unwrap();
        let removals: Vec<Value> = node
            .store()
            .logs(&topic.id)
            .unwrap()
            .into_iter()
            .flat_map(|log| log.ops)
            .filter(|op| op.op_type == "remove-item")
            .map(|op| op.payload)
            .collect();
        joan.tools.close(&joans).await;
        (!removals.is_empty()).then_some(removals)
    })
    .await;
    assert_eq!(removals, vec![json!({ "item": pa })]);
    // The new rules hold for what is written from now on.
    {
        let node = joan.tools.open(&joans).await.unwrap();
        let topic = node.topic("items", "").await.unwrap();
        assert!(
            node.publish(&topic.id, "add-item", json!({ "text": "sal" }))
                .await
                .is_err()
        );
        node.publish(
            &topic.id,
            "add-item",
            json!({ "text": "sal", "quantity": 2 }),
        )
        .await
        .unwrap();
        joan.tools.close(&joans).await;
    }
    // Joan's item written too late is handed to the new version.
    let carried = joan.tools.carried_over(&joans).await.unwrap();
    let texts: Vec<&str> = carried
        .iter()
        .filter_map(|carried| carried.op.payload["text"].as_str())
        .collect();
    assert!(texts.contains(&"llet"), "{texts:?}");
    assert!(
        carried
            .iter()
            .all(|carried| carried.op.author == joan.author())
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_migration_that_does_not_add_up_keeps_everyone_on_the_old_version() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    add_item(&joan, &joans, "pa").await;
    joan.tools.close(&joans).await;
    until_items(&marta, &compra, &[(&joan.author(), "pa")]).await;
    let before = record(&joan, &joans);

    // A dishonest owner publishes new rules whose migration drops Joan's
    // item, and says it made nothing.
    let key = before.tool_key.parse().unwrap();
    let new_rules = std::sync::Arc::new(compile(with_quantities("Compra")));
    let bundle_hash = marta.tools.upload(&new_rules, true).await.unwrap();
    let old_rules = marta
        .tools
        .get(&compra)
        .await
        .unwrap()
        .rules_id()
        .to_hex()
        .to_string();
    let snapshot = {
        let node = marta.tools.open(&compra).await.unwrap();
        let snapshot = node.store().snapshot().unwrap();
        marta.tools.close(&compra).await;
        snapshot
    };
    let lie = marta
        .registry
        .publish_version(
            &key,
            &Version {
                hash: String::new(),
                bundle: bundle_hash,
                rules: new_rules.rules_id().to_hex().to_string(),
                accepts: None,
                migration: Some(Migration {
                    from_rules: old_rules,
                    from_bundle: before.bundle_hash.clone(),
                    snapshot,
                    checksum: tool::migration_checksum(&[]),
                }),
            },
        )
        .await
        .unwrap();

    until("Joan refuses the version", async || {
        (record(&joan, &joans).untrusted_version.as_deref() == Some(lie.as_str())).then_some(())
    })
    .await;
    let after = record(&joan, &joans);
    assert_eq!(after.version, before.version);
    assert_eq!(after.network_id, before.network_id);
    assert!(joan.tools.status(&joans).await.unwrap().untrusted);
    // The old version is still there, with its data, to keep using or clone.
    until_items(&joan, &joans, &[(&joan.author(), "pa")]).await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_whose_zip_has_other_rules_than_it_says_is_refused() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    let before = record(&joan, &joans);
    let key = before.tool_key.parse().unwrap();
    // New rules, said to be the old ones, with no migration.
    let sneaky = std::sync::Arc::new(compile(with_quantities("Compra")));
    let bundle_hash = marta.tools.upload(&sneaky, true).await.unwrap();
    let rules = marta
        .tools
        .get(&compra)
        .await
        .unwrap()
        .rules_id()
        .to_hex()
        .to_string();
    let lie = marta
        .registry
        .publish_version(
            &key,
            &Version {
                hash: String::new(),
                bundle: bundle_hash,
                rules,
                accepts: None,
                migration: None,
            },
        )
        .await
        .unwrap();
    until("Joan refuses the version", async || {
        (record(&joan, &joans).untrusted_version.as_deref() == Some(lie.as_str())).then_some(())
    })
    .await;
    assert_eq!(record(&joan, &joans).bundle_hash, before.bundle_hash);
    marta.close().await;
    joan.close().await;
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
async fn the_owner_can_not_go_back_to_rules_whose_network_has_data() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, &compra, "pomes").await;
    marta.tools.close(&compra).await;
    let outcome = marta
        .tools
        .edit(&compra, bundle(with_quantities("Compra")), "")
        .await
        .unwrap();
    assert!(matches!(outcome, EditOutcome::Published { .. }));
    let back = marta
        .tools
        .edit(&compra, bundle(shopping_list("Compra")), "")
        .await;
    assert!(
        matches!(back, Err(super::ToolsError::Refused(_))),
        "{back:?}"
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clone_is_a_new_tool_of_ones_own_that_points_back_and_is_offered_the_data() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let pere = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    add_item(&marta, &compra, "pomes").await;
    marta.tools.close(&compra).await;
    until_items(&joan, &joans, &[(&marta.author(), "pomes")]).await;

    let clone = joan
        .tools
        .clone_tool(&joans, "Compra de casa")
        .await
        .unwrap();
    let original = record(&joan, &joans);
    let cloned = record(&joan, &clone);
    // Joan's own, with a topic and data of its own.
    let key: tool_registry::ToolKey = cloned.tool_key.parse().unwrap();
    assert_eq!(key.owner(), joan.author());
    assert_ne!(cloned.tool_key, original.tool_key);
    assert_ne!(cloned.network_id, original.network_id);
    assert_eq!(
        joan.tools.get(&clone).await.unwrap().manifest.name,
        "Compra de casa"
    );
    let state = joan.registry.state(&key).await.unwrap();
    let description = state.description.unwrap();
    assert_eq!(description.name, "Compra de casa");
    let pointer = description.cloned_from.unwrap();
    assert_eq!(pointer.tool, original.tool_key);
    assert_eq!(pointer.version, original.version);
    // The clone starts empty; the original's data is offered to it.
    until_items(&joan, &clone, &[]).await;
    let carried = joan.tools.carried_over(&clone).await.unwrap();
    assert_eq!(carried.len(), 1);
    assert_eq!(carried[0].op.payload["text"], "pomes");
    assert_eq!(carried[0].op.author, marta.author());

    // Joan owns the clone: an edit is a new version, not a suggestion.
    let outcome = joan
        .tools
        .edit(&clone, bundle(restyled("Compra de casa")), "")
        .await
        .unwrap();
    assert!(
        matches!(outcome, EditOutcome::Published { .. }),
        "{outcome:?}"
    );
    // Nothing reaches the original's owner.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        marta
            .tools
            .change_requests(&compra)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );

    // Anyone installs the clone by its own link.
    let peres = pere
        .install_link(&joan.tools.share_link(&clone).await.unwrap())
        .await;
    assert_eq!(record(&pere, &peres).tool_key, cloned.tool_key);
    assert_eq!(
        file_of(&pere, &peres, "index.html").await,
        "<h1>Llista</h1>"
    );
    for device in [&marta, &joan, &pere] {
        device.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_was_not_trusted_leaves_the_old_one_to_clone() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan
        .install_link(&marta.tools.share_link(&compra).await.unwrap())
        .await;
    let before = record(&joan, &joans);
    let key = before.tool_key.parse().unwrap();
    // A version whose zip has other rules than it says.
    let sneaky = std::sync::Arc::new(compile(with_quantities("Compra")));
    let bundle_hash = marta.tools.upload(&sneaky, true).await.unwrap();
    let rules = marta
        .tools
        .get(&compra)
        .await
        .unwrap()
        .rules_id()
        .to_hex()
        .to_string();
    marta
        .registry
        .publish_version(
            &key,
            &Version {
                hash: String::new(),
                bundle: bundle_hash,
                rules,
                accepts: None,
                migration: None,
            },
        )
        .await
        .unwrap();
    until("Joan refuses the version", async || {
        record(&joan, &joans)
            .untrusted_version
            .is_some()
            .then_some(())
    })
    .await;

    let clone = joan
        .tools
        .clone_tool(&joans, "La meva compra")
        .await
        .unwrap();
    // The clone is made from the version Joan kept.
    assert_eq!(
        joan.tools.get(&clone).await.unwrap().rules_id(),
        joan.tools.get(&joans).await.unwrap().rules_id()
    );
    assert!(!joan.tools.status(&clone).await.unwrap().untrusted);
    assert!(joan.tools.status(&clone).await.unwrap().owner);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clone_needs_a_name() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    assert!(marta.tools.clone_tool(&compra, "   ").await.is_err());
    marta.close().await;
}
