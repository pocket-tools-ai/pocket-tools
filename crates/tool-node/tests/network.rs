mod fixtures;

use std::{path::Path, time::Duration};

use fixtures::{open_list, open_list_through, until_writable};
use serde_json::json;
use tool::{Author, Op, TopicId};
use tool_node::{
    Access, Credentials, NodeEvent, ToolNode, ToolNodeError, ToolTopic,
    testing::{MemRelay, ops_in},
};
use tool_store::{StoreError, WriteRejection};

/// The list on its author's device.
async fn open(dir: &Path, credentials: &Credentials) -> ToolNode {
    open_list(dir, credentials, credentials).await
}

/// The list on its author's device, kept in step with the relay.
async fn open_through(dir: &Path, credentials: &Credentials, relay: &MemRelay) -> ToolNode {
    open_list_through(dir, credentials, credentials, Some(relay.relays())).await
}

/// What `author` published in the topic, as the node has it now.
fn ops_by(node: &ToolNode, topic: TopicId, author: Author) -> Vec<Op> {
    ops_in(node, topic)
        .into_iter()
        .filter(|op| op.written.author == author)
        .collect()
}

/// What `author` published in the topic, once the node has some of it.
async fn until_ops_by(node: &ToolNode, topic: TopicId, author: Author) -> Vec<Op> {
    until_ops_by_at_least(node, topic, author, 1).await
}

async fn until_ops_by_at_least(
    node: &ToolNode,
    topic: TopicId,
    author: Author,
    count: usize,
) -> Vec<Op> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let ops = ops_by(node, topic, author);
            if ops.len() >= count {
                return ops;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the operations arrived in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_published_operation_reaches_the_log_signed_by_this_device() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network
        .subscribe_to_public_topic("items", "")
        .await
        .unwrap();

    let hash = items
        .publish("add-item", json!({ "text": "pomes" }), Vec::new())
        .await
        .unwrap();

    let ops = ops_by(&network, items.id(), network.author());
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].hash, hash);
    assert_eq!(ops[0].written.author, network.author());
    assert_eq!(ops[0].written.payload, json!({ "text": "pomes" }));
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn rules_reach_what_the_payload_refers_to() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network
        .subscribe_to_public_topic("items", "")
        .await
        .unwrap();
    let pomes = items
        .publish("add-item", json!({ "text": "pomes" }), Vec::new())
        .await
        .unwrap();
    items
        .publish("add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();
    items
        .publish("remove-item", json!({ "item": pomes }), Vec::new())
        .await
        .unwrap();

    // What this device does not have, it can't judge: nothing is signed.
    let elsewhere = tool::OpHash::of(b"not on this device");
    let unknown = items
        .publish("remove-item", json!({ "item": elsewhere }), Vec::new())
        .await;
    assert!(matches!(
        unknown,
        Err(ToolNodeError::Store(StoreError::NamesMissingOp(tool::MissingOp(missing)))) if missing == elsewhere
    ));

    let ops = ops_by(&network, items.id(), network.author());
    assert_eq!(ops.len(), 3);
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rules_refuse_before_anything_is_signed() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network
        .subscribe_to_public_topic("items", "")
        .await
        .unwrap();

    let blank = items
        .publish("add-item", json!({ "text": "  " }), Vec::new())
        .await;
    assert!(matches!(
        blank,
        Err(ToolNodeError::Store(StoreError::Rejected(
            WriteRejection::Rules(tool::RulesRejection::NotTrue(_))
        )))
    ));
    let wrong_shape = items
        .publish("add-item", json!({ "text": 3 }), Vec::new())
        .await;
    assert!(matches!(
        wrong_shape,
        Err(ToolNodeError::Store(StoreError::Rejected(
            WriteRejection::Rules(tool::RulesRejection::Schema(_))
        )))
    ));

    assert_eq!(ops_by(&network, items.id(), network.author()), Vec::new());
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_is_still_there_after_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    {
        let network = open(dir.path(), &credentials).await;
        let items = network
            .subscribe_to_public_topic("items", "")
            .await
            .unwrap();
        items
            .publish("add-item", json!({ "text": "pomes" }), Vec::new())
            .await
            .unwrap();
        network.close().await;
    };

    let reopened = open(dir.path(), &credentials).await;
    let items = reopened
        .subscribe_to_public_topic("items", "")
        .await
        .unwrap();
    items
        .publish("add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();
    let texts: Vec<_> = ops_by(&reopened, items.id(), reopened.author())
        .into_iter()
        .map(|op| op.written.payload["text"].clone())
        .collect();
    assert_eq!(texts, vec![json!("pomes"), json!("pa")]);
    reopened.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_catch_up_through_the_relay() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_through(martas_dir.path(), &martas, &relay).await;
    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;

    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    items
        .publish("add-item", json!({ "text": "pomes" }), Vec::new())
        .await
        .unwrap();

    let joans_items = joan.subscribe_to_public_topic("items", "").await.unwrap();
    let seen = until_ops_by(&joan, joans_items.id(), marta.author()).await;
    assert_eq!(seen[0].written.payload, json!({ "text": "pomes" }));
    assert_eq!(seen[0].written.author, marta.author());

    joans_items
        .publish("add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();
    let seen = until_ops_by(&marta, items.id(), joan.author()).await;
    assert_eq!(seen[0].written.payload, json!({ "text": "pa" }));

    // Joan's rules read Marta's item on his device, and hers on hers.
    let removes_pomes =
        json!({ "item": until_ops_by(&joan, joans_items.id(), marta.author()).await[0].hash });
    joans_items
        .publish("remove-item", removes_pomes.clone(), Vec::new())
        .await
        .unwrap();
    let seen = until_ops_by_at_least(&marta, items.id(), joan.author(), 2).await;
    assert_eq!(seen[1].written.payload, removes_pomes);

    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_published_reaches_the_relay_before_the_tool_closes() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_through(martas_dir.path(), &martas, &relay).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    items
        .publish("add-item", json!({ "text": "pomes" }), Vec::new())
        .await
        .unwrap();
    // Left at once.
    marta.close_once_delivered(Duration::from_secs(10)).await;
    assert!(
        relay.count_operations_of(&marta.author()) >= 2,
        "her version and her item"
    );

    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    let joans_items = joan.subscribe_to_public_topic("items", "").await.unwrap();
    let seen = until_ops_by(&joan, joans_items.id(), marta.author()).await;
    assert_eq!(seen[0].written.payload, json!({ "text": "pomes" }));
    joan.close().await;
}

/// A relay that hands one topic's operations over as another's: they were
/// written in the first, so the second never takes them in.
#[tokio::test(flavor = "multi_thread")]
async fn an_operation_replayed_into_another_topic_is_refused() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_through(martas_dir.path(), &martas, &relay).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    items
        .publish("add-item", json!({ "text": "pomes" }), Vec::new())
        .await
        .unwrap();
    let p2panda_topic = |id: tool_node::TopicId| p2panda::Topic::from(*id.as_bytes());
    let weekend = marta
        .subscribe_to_public_topic("items", "weekend")
        .await
        .unwrap()
        .id();
    marta.close_once_delivered(Duration::from_secs(10)).await;
    let replayed = relay.operations_of(&p2panda_topic(items.id()));
    assert!(!replayed.is_empty());
    relay.insert_unchecked(p2panda_topic(weekend), replayed);

    // Joan never opens the topic it was written in: it reaches him only as
    // the other's.
    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;
    let joans_weekend = joan
        .subscribe_to_public_topic("items", "weekend")
        .await
        .unwrap();
    // Long enough for anything that could arrive to arrive.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(ops_by(&joan, joans_weekend.id(), marta.author()).is_empty());
    joan.close().await;
}

async fn texts_by(node: &ToolNode, topic: TopicId, author: Author) -> Vec<String> {
    ops_by(node, topic, author)
        .iter()
        .map(|op| {
            op.written.payload["text"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

async fn until_texts(node: &ToolNode, topic: TopicId, author: Author, expected: &[&str]) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while texts_by(node, topic, author).await != expected {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the texts arrived in time");
}

async fn until_members(space: &ToolTopic, expected: usize) {
    let mut members = space.members().unwrap();
    tokio::time::timeout(
        Duration::from_secs(10),
        members.wait_for(|members| members.len() == expected),
    )
    .await
    .expect("the members changed in time")
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_private_topic_reaches_only_its_members() {
    let relay = MemRelay::default();
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let martas = Credentials::generate();
    let marta = open_through(dirs[0].path(), &martas, &relay).await;
    let joan = open_list_through(
        dirs[1].path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    let pere = open_list_through(
        dirs[2].path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;
    until_writable(&pere).await;

    let secrets = marta.create_private_topic("secrets").await.unwrap();
    // Marta shares the ref however the tool chooses to.
    let joans_secrets = joan
        .join_private_topic("secrets", secrets.id())
        .await
        .unwrap();
    let peres_secrets = pere
        .join_private_topic("secrets", secrets.id())
        .await
        .unwrap();
    let joans_bundle = joan.key_bundle().await.unwrap();
    secrets
        .add_member(&joans_bundle, Access::Write)
        .await
        .unwrap();
    secrets
        .publish("add-item", json!({ "text": "sorpresa" }), Vec::new())
        .await
        .unwrap();

    until_texts(&joan, joans_secrets.id(), marta.author(), &["sorpresa"]).await;
    until_members(&joans_secrets, 2).await;
    joans_secrets
        .publish("add-item", json!({ "text": "pastís" }), Vec::new())
        .await
        .unwrap();
    until_texts(&marta, secrets.id(), joan.author(), &["pastís"]).await;

    let mut martas_events = marta.events();
    secrets.remove_member(&joan.author()).await.unwrap();
    until_members(&secrets, 1).await;
    let told = async {
        loop {
            if let NodeEvent::MembersChanged(topic) = martas_events.recv().await.unwrap() {
                return topic;
            }
        }
    };
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), told).await,
        Ok(secrets.id()),
        "the node tells which topic's members changed"
    );
    secrets
        .publish("add-item", json!({ "text": "només jo" }), Vec::new())
        .await
        .unwrap();

    // Long enough for anything that could arrive to arrive.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        texts_by(&joan, joans_secrets.id(), marta.author()).await,
        ["sorpresa"]
    );
    assert!(
        texts_by(&pere, peres_secrets.id(), marta.author())
            .await
            .is_empty()
    );
    assert!(
        peres_secrets.members().unwrap().borrow().is_empty(),
        "Pere was never let in"
    );

    for node in [&marta, &joan, &pere] {
        node.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn private_and_public_topics_are_reached_differently() {
    let dir = tempfile::tempdir().unwrap();
    let node = open(dir.path(), &Credentials::generate()).await;
    assert!(matches!(
        node.create_private_topic("items").await,
        Err(ToolNodeError::Store(StoreError::PublicTopicType(_)))
    ));
    assert!(matches!(
        node.subscribe_to_public_topic("secrets", "").await,
        Err(ToolNodeError::Store(StoreError::PrivateTopicType(_)))
    ));
    let items = node.subscribe_to_public_topic("items", "").await.unwrap();
    assert!(matches!(items.members(), Err(ToolNodeError::NotPrivate(_))));
    let nobody = items.remove_member(&node.author()).await;
    assert!(matches!(nobody, Err(ToolNodeError::NotPrivate(_))));
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_topic_left_is_neither_synced_nor_listed_until_opened_again() {
    let dir = tempfile::tempdir().unwrap();
    let node = open(dir.path(), &Credentials::generate()).await;
    let items = node.subscribe_to_public_topic("items", "").await.unwrap();
    let secrets = node.create_private_topic("secrets").await.unwrap();
    assert_eq!(node.list_topics().unwrap().len(), 2);

    node.unsubscribe_from_topic(&items.id()).await.unwrap();
    node.unsubscribe_from_topic(&secrets.id()).await.unwrap();
    assert!(node.list_topics().unwrap().is_empty());
    assert!(node.get_open_topic(&items.id()).is_err());
    assert!(node.get_open_topic(&secrets.id()).is_err());

    let again = node.subscribe_to_public_topic("items", "").await.unwrap();
    assert_eq!(again.id(), items.id());
    again
        .publish("add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pushed_operation_is_brought_and_notified_with_its_topic_closed() {
    let relay = MemRelay::default();
    let (martas_dir, joans_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (martas, joans) = (Credentials::generate(), Credentials::generate());
    let marta = open_through(martas_dir.path(), &martas, &relay).await;
    let joan = open_list_through(joans_dir.path(), &joans, &martas, Some(relay.relays())).await;
    until_writable(&joan).await;
    // Joan follows the list, then closes the tool.
    let followed = joan
        .subscribe_to_public_topic("items", "")
        .await
        .unwrap()
        .id();
    joan.close().await;
    assert_eq!(
        tool_node::subscribed_topics_in(joans_dir.path()).unwrap(),
        [followed]
    );

    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    let pomes = items
        .publish("add-item", json!({ "text": "pomes" }), Vec::new())
        .await
        .unwrap();
    let removed = items
        .publish("remove-item", json!({ "item": pomes }), Vec::new())
        .await
        .unwrap();

    // As a push for it wakes Joan's device: the tool opens with no topic.
    let joan = open_list_through(joans_dir.path(), &joans, &martas, Some(relay.relays())).await;
    let notification = tokio::time::timeout(
        Duration::from_secs(30),
        joan.notification_once_valid(&followed, &removed),
    )
    .await
    .expect("the operation arrived in time")
    .unwrap()
    .expect("the notification tells of a removal");
    assert_eq!(notification.body, "Fora: pomes");
    // Nobody is told of their own.
    let own = marta.notification_once_valid(&items.id(), &removed).await;
    assert!(own.unwrap().is_none());

    marta.close().await;
    joan.close().await;
}

/// Needs the internet: `cargo test -p tool-node --test network -- --ignored`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs n0's relay on the internet"]
async fn a_node_homes_on_the_iroh_relay_it_is_given() {
    let relay: tool_node::RelayUrl = "https://euc1-1.relay.n0.iroh.link.".parse().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let tool = fixtures::list_tool_of(fixtures::key_of(&credentials), "");
    let blobs = fixtures::blobs_in(dir.path()).await;
    let node = ToolNode::open(tool_node::ToolNodeConfig {
        tool,
        credentials,
        blobs,
        relays: None,
        iroh_relay: Some(relay.clone()),
        dir: dir.path().to_path_buf(),
    })
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(30), async {
        while !node
            .endpoint_addr()
            .await
            .unwrap()
            .relay_urls()
            .any(|url| *url == relay)
        {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await
    .expect("the node reached the relay in time");
    node.close().await;
}
