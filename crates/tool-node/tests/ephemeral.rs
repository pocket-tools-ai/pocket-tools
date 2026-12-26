mod fixtures;

use std::{path::Path, time::Duration};

use fixtures::{open_list, until_writable};
use serde_json::{Value, json};
use tool_node::{
    Access, Credentials, EphemeralMessage, NodeEvent, ToolNode, ToolNodeError, testing::ops_in,
};
use tool_store::{EphemeralRefusal, StoreError};

/// The list on its author's device.
async fn open(dir: &Path) -> (ToolNode, Credentials) {
    let author = Credentials::generate();
    (open_list(dir, &author, &author).await, author)
}

/// The list on someone else's device, once the author's version reached it.
async fn open_of(dir: &Path, author: &Credentials) -> ToolNode {
    let node = open_list(dir, &Credentials::generate(), author).await;
    until_writable(&node).await;
    node
}

/// Sends until `to` hears it: peers take a moment to find each other, and a
/// short-lived message reaches only those already connected.
async fn until_heard(
    send: impl AsyncFn(Value) -> Result<(), ToolNodeError>,
    to: &ToolNode,
    payload: Value,
) -> EphemeralMessage {
    let mut events = to.events();
    let heard = async {
        loop {
            if let NodeEvent::EphemeralReceived(message) = events.recv().await.unwrap() {
                return message;
            }
        }
    };
    tokio::pin!(heard);
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            send(payload.clone()).await.unwrap();
            let again = tokio::time::sleep(Duration::from_millis(300));
            tokio::select! {
                message = &mut heard => return message,
                () = again => continue,
            }
        }
    })
    .await
    .expect("the message was heard in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_short_lived_message_reaches_whoever_has_the_tool_open_and_is_not_kept() {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (marta, martas) = open(dirs[0].path()).await;
    let joan = open_of(dirs[1].path(), &martas).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    let joans_items = joan.subscribe_to_public_topic("items", "").await.unwrap();

    let typing = async |payload| items.send_ephemeral("typing", payload).await;
    let heard = until_heard(typing, &joan, json!({ "text": "pom" })).await;
    assert_eq!(heard.topic_id, items.id());
    assert_eq!(heard.author, marta.author());
    assert_eq!(heard.message_type, "typing");
    assert_eq!(heard.payload, json!({ "text": "pom" }));
    assert!(
        ops_in(&joan, joans_items.id()).is_empty(),
        "nothing was stored"
    );

    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_does_not_fit_its_type_is_not_sent() {
    let dir = tempfile::tempdir().unwrap();
    let (marta, _) = open(dir.path()).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();

    let wrong_shape = items.send_ephemeral("typing", json!({ "text": 3 })).await;
    assert!(matches!(
        wrong_shape,
        Err(ToolNodeError::Ephemeral(EphemeralRefusal::Schema(_)))
    ));
    let unknown_type = items.send_ephemeral("cursor", json!({})).await;
    assert!(matches!(
        unknown_type,
        Err(ToolNodeError::Ephemeral(EphemeralRefusal::Store(
            StoreError::UnknownTopicType(_)
        )))
    ));
    let too_big = items
        .send_ephemeral("typing", json!({ "text": "a".repeat(5000) }))
        .await;
    assert!(matches!(
        too_big,
        Err(ToolNodeError::Ephemeral(EphemeralRefusal::TooLarge { .. }))
    ));

    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn in_a_private_topic_only_those_who_may_write_send() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let (marta, martas) = open(dirs[0].path()).await;
    let joan = open_of(dirs[1].path(), &martas).await;
    let pere = open_of(dirs[2].path(), &martas).await;
    let secrets = marta.create_private_topic("secrets").await.unwrap();
    let joans_secrets = joan
        .join_private_topic("secrets", secrets.id())
        .await
        .unwrap();
    let peres_secrets = pere
        .join_private_topic("secrets", secrets.id())
        .await
        .unwrap();

    let refused = peres_secrets
        .send_ephemeral("typing", json!({ "text": "hola" }))
        .await;
    assert!(
        matches!(refused, Err(ToolNodeError::MayNotSend)),
        "someone not let in cannot send"
    );

    secrets
        .add_member(&joan.key_bundle().await.unwrap(), Access::Write)
        .await
        .unwrap();
    let mut joans_members = joans_secrets.members().unwrap();
    tokio::time::timeout(
        Duration::from_secs(30),
        joans_members.wait_for(|members| members.len() == 2),
    )
    .await
    .expect("Joan was let in in time")
    .unwrap();
    let martas_typing = async |payload| secrets.send_ephemeral("typing", payload).await;
    let heard = until_heard(martas_typing, &joan, json!({ "text": "sorpresa" })).await;
    assert_eq!(heard.author, marta.author());
    let joans_typing = async |payload| joans_secrets.send_ephemeral("typing", payload).await;
    let answer = until_heard(joans_typing, &marta, json!({ "text": "gràcies" })).await;
    assert_eq!(answer.author, joan.author());

    for node in [&marta, &joan, &pere] {
        node.close().await;
    }
}
