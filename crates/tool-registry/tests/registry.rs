use std::time::Duration;

use mailbox_client::backends::mem::MemMailbox;
use serde_json::json;
use tool_node::{Credentials, MailboxOperation, NodeError, Rejection, ToolNodeError};
use tool_registry::{Description, Registry, RegistryError, ToolState, Version};

async fn registries(count: usize) -> (Vec<tempfile::TempDir>, Vec<Registry>) {
    let mailbox = MemMailbox::<MailboxOperation>::new();
    let mut dirs = Vec::new();
    let mut registries = Vec::new();
    for _ in 0..count {
        let dir = tempfile::tempdir().unwrap();
        let registry = Registry::open(Credentials::generate(), dir.path())
            .await
            .unwrap();
        registry.node().add_mailbox(mailbox.client()).await;
        dirs.push(dir);
        registries.push(registry);
    }
    (dirs, registries)
}

fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

fn version(bundle: &str) -> Version {
    Version {
        hash: String::new(),
        bundle: hash(bundle),
        rules: hash("rules"),
        accepts: None,
        migration: None,
    }
}

async fn until(
    registry: &Registry,
    key: &tool_registry::ToolKey,
    done: impl Fn(&ToolState) -> bool,
) -> ToolState {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let state = registry.state(key).await.unwrap();
            if done(&state) {
                return state;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the tool's topic arrived in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tools_versions_and_change_requests_reach_everyone() {
    let (_dirs, registries) = registries(2).await;
    let [owner, other] = [&registries[0], &registries[1]];
    let key = owner.new_key();
    owner
        .describe(
            &key,
            &Description {
                name: "Compra".to_string(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let first = owner.publish_version(&key, &version("v1")).await.unwrap();

    let state = other
        .wait_for_version(&key, Duration::from_secs(15))
        .await
        .unwrap();
    assert_eq!(state.description.as_ref().unwrap().name, "Compra");
    assert_eq!(state.latest_version().unwrap().hash, first);

    let request = other
        .request_change(&key, &hash("v2"), &hash("rules"), &first, "Posa-hi preus")
        .await
        .unwrap();
    let state = until(owner, &key, |state| {
        !state.open_change_requests().is_empty()
    })
    .await;
    assert_eq!(state.open_change_requests()[0].summary, "Posa-hi preus");
    assert_eq!(state.open_change_requests()[0].author, other.author());

    let accepted = Version {
        accepts: Some(request),
        ..version("v2")
    };
    let second = owner.publish_version(&key, &accepted).await.unwrap();
    let state = until(other, &key, |state| state.versions.len() == 2).await;
    assert_eq!(state.latest_version().unwrap().hash, second);
    assert!(state.open_change_requests().is_empty());
    for registry in &registries {
        registry.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_owner_describes_a_tool_and_publishes_its_versions() {
    let (_dirs, registries) = registries(2).await;
    let [owner, other] = [&registries[0], &registries[1]];
    let key = owner.new_key();
    owner.publish_version(&key, &version("v1")).await.unwrap();

    assert!(matches!(
        other.publish_version(&key, &version("evil")).await,
        Err(RegistryError::NotTheOwner(_))
    ));
    // Going around the registry: the rules refuse it before it is signed.
    let topic = other.follow(&key).await.unwrap();
    for (op_type, payload) in [
        ("version", version("evil").payload()),
        ("description", json!({ "name": "Meva" })),
    ] {
        let forged = other.node().publish(&topic, op_type, payload).await;
        assert!(
            matches!(
                forged,
                Err(ToolNodeError::Node(NodeError::Rejected(
                    Rejection::Validation(_)
                )))
            ),
            "{forged:?}"
        );
    }
    // A change request must be built on a version that exists.
    let dangling = other
        .request_change(&key, &hash("v2"), &hash("rules"), &hash("nowhere"), "?")
        .await;
    assert!(dangling.is_err());
    for registry in &registries {
        registry.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_can_only_accept_a_change_request_that_exists() {
    let (_dirs, registries) = registries(1).await;
    let owner = &registries[0];
    let key = owner.new_key();
    let first = owner.publish_version(&key, &version("v1")).await.unwrap();
    let accepts_a_version = Version {
        accepts: Some(first),
        ..version("v2")
    };
    assert!(
        owner
            .publish_version(&key, &accepts_a_version)
            .await
            .is_err()
    );
    owner.close().await;
}
