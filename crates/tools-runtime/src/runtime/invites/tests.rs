use tool_node::testing::MemRelay;

use super::*;
use crate::testing::{Device, record, restyled, shopping_list, until};

async fn join(device: &Device, code: InviteCode) -> ToolId {
    match device.tools.open_invite(code).await.unwrap() {
        OpenedInvite::ToJoin(tool) => device.tools.install(tool).await.unwrap(),
        other => panic!("nobody was invited to a new tool: {other:?}"),
    }
}

async fn invite(device: &Device, tool_id: ToolId) -> InviteCode {
    let code = device.tools.invite_code(tool_id).await.unwrap();
    code.expect("the tool has an invite link")
}

async fn leads_nowhere(device: &Device, code: InviteCode) -> bool {
    let opened = device.tools.open_invite(code).await.unwrap();
    matches!(opened, OpenedInvite::LeadsNowhere)
}

#[tokio::test(flavor = "multi_thread")]
async fn everyone_in_a_tool_invites_with_the_same_link() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = marta.another_device(&relay).await;
    let pere = marta.another_device(&relay).await;
    let compra = marta.create(shopping_list()).await;

    let martas = invite(&marta, compra).await;
    assert_eq!(join(&joan, martas).await, compra);
    assert_eq!(invite(&joan, compra).await, martas);
    assert_eq!(join(&pere, martas).await, compra);

    for device in [&marta, &joan, &pere] {
        device.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_was_reset_lets_nobody_else_in_and_puts_nobody_out() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = marta.another_device(&relay).await;
    let pere = marta.another_device(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let old = invite(&marta, compra).await;
    join(&joan, old).await;

    let new = marta.tools.reset_invite_link(compra).await.unwrap();

    assert!(leads_nowhere(&pere, old).await);
    let joans = joan.tools.open_invite(old).await.unwrap();
    assert!(matches!(joans, OpenedInvite::AlreadyInstalled(id) if id == compra));
    assert_eq!(invite(&joan, compra).await, new);
    assert_eq!(join(&pere, new).await, compra);
    for device in [&marta, &joan, &pere] {
        device.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_its_author_resets_a_tools_link_and_others_links_lead_nowhere() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = marta.another_device(&relay).await;
    let pere = marta.another_device(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let code = invite(&marta, compra).await;
    join(&joan, code).await;

    let reset = joan.tools.reset_invite_link(compra).await;
    assert!(matches!(reset, Err(ToolsRuntimeError::Refused(_))));
    let bundle = record(&joan, compra).bundle_hash;
    let links = joan.tools.invite_links().unwrap();
    let as_if_made_by = |made_by: Author| LinkedTool {
        network: record(&joan, compra).network_id,
        made_by,
        authors: vec![joan.author()],
    };
    let martas = as_if_made_by(marta.author());
    let changed = links.publish_invite_link(&martas, &bundle).await;
    assert_eq!(changed.unwrap(), None);
    let joans_own = as_if_made_by(joan.author());
    let joans_own = links.publish_invite_link(&joans_own, &bundle).await;

    assert!(leads_nowhere(&pere, joans_own.unwrap().unwrap()).await);
    assert_eq!(join(&pere, code).await, compra);
    for device in [&marta, &joan, &pere] {
        device.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_leads_to_the_newest_version_and_stays_the_same() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let code = invite(&marta, compra).await;

    marta
        .tools
        .publish_new_version(compra, restyled().bundle())
        .await
        .unwrap();

    let newest = record(&marta, compra).bundle_hash;
    let links = marta.tools.invite_links().unwrap().clone();
    until("the link leads to the newest version", async || {
        let invited = links.open_invite_link(&code).await.unwrap();
        (invited.map(|invited| invited.bundle) == Some(newest)).then_some(())
    })
    .await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_opened_before_opens_the_tool_without_the_relay() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = marta.another_device(&relay).await;
    let pere = marta.another_device(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let code = invite(&marta, compra).await;
    join(&joan, code).await;

    marta.invite_links.fail(true);

    let joans = joan.tools.open_invite(code).await.unwrap();
    assert!(matches!(joans, OpenedInvite::AlreadyInstalled(id) if id == compra));
    let peres = pere.tools.open_invite(code).await;
    assert!(matches!(
        peres,
        Err(ToolsRuntimeError::InviteLinks(
            InviteLinksError::NotReached(_)
        ))
    ));
    joan.tools.uninstall(compra).await.unwrap();
    assert!(joan.tools.open_invite(code).await.is_err());
    for device in [&marta, &joan, &pere] {
        device.close().await;
    }
}
