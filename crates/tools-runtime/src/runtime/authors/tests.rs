use std::time::Duration;

use super::*;
use crate::{
    AvatarChange, OpenedInvite, RequestNews, ToolsChange,
    testing::{
        Device, MemRelay, page_of, record, reopen_on_newer_version, restyled, shopping_list, until,
        wait_for_changes,
    },
};

/// Marta made the tool, and Joan joined with her link.
struct MartaAndJoan {
    relay: MemRelay,
    marta: Device,
    joan: Device,
    compra: ToolId,
}

impl MartaAndJoan {
    async fn new() -> Self {
        let relay = MemRelay::default();
        let marta = Device::new(&relay).await;
        let joan = marta.another_device(&relay).await;
        marta.set_name("Marta").await;
        joan.set_name("Joan").await;
        let compra = marta.create(shopping_list()).await;
        let code = marta.tools.invite_code(compra).await.unwrap().unwrap();
        let OpenedInvite::ToJoin(tool) = joan.tools.open_invite(code).await.unwrap() else {
            panic!("Joan was not invited");
        };
        joan.tools.install(tool).await.unwrap();
        MartaAndJoan {
            relay,
            marta,
            joan,
            compra,
        }
    }

    async fn with_both_authors() -> Self {
        let both = Box::pin(Self::new()).await;
        both.joan.tools.ask_to_be_author(both.compra).await.unwrap();
        let request = both.until_marta_is_asked().await;
        let accepting = both.marta.tools.accept_author(both.compra, request.hash);
        accepting.await.unwrap();
        both.until_authors(&both.joan, 2).await;
        both
    }

    async fn until_marta_is_asked(&self) -> AuthorRequestInfo {
        until("the request reaches Marta", async || {
            let_sync(&self.marta, self.compra).await;
            let requests = self.marta.tools.author_requests(self.compra);
            requests.unwrap().into_iter().next()
        })
        .await
    }

    async fn until_authors(&self, device: &Device, count: usize) {
        until("the device hears who the authors are", async || {
            let_sync(device, self.compra).await;
            let known = device.tools.tool_authors(self.compra).await.unwrap();
            (known.authors.len() == count).then_some(())
        })
        .await;
    }

    async fn close(&self) {
        self.marta.close().await;
        self.joan.close().await;
    }
}

async fn let_sync(device: &Device, tool_id: ToolId) {
    device.tools.open(tool_id).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    device.tools.close_and_wait(tool_id).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_who_is_accepted_publishes_and_leads_the_link_as_who_made_it_does() {
    let both = Box::pin(MartaAndJoan::new()).await;
    let (marta, joan, compra) = (&both.marta, &both.joan, both.compra);
    let mut joans_changes = Box::pin(joan.tools.changes());
    assert!(!joan.tools.tool_info(compra).await.unwrap().is_author);

    joan.tools.ask_to_be_author(compra).await.unwrap();
    let asked = joan.tools.tool_authors(compra).await.unwrap();
    assert!(asked.is_waiting_to_be_author);
    let request = both.until_marta_is_asked().await;
    assert_eq!(request.name, "Joan");
    marta
        .tools
        .accept_author(compra, request.hash)
        .await
        .unwrap();
    assert!(marta.tools.author_requests(compra).unwrap().is_empty());
    both.until_authors(joan, 2).await;
    wait_for_changes(&mut joans_changes, &[ToolsChange::Tool { tool_id: compra }]).await;
    assert!(joan.tools.tool_info(compra).await.unwrap().is_author);

    let publishing = joan.tools.publish_new_version(compra, restyled().bundle());
    publishing.await.unwrap();
    joan.tools.close_and_wait(compra).await;
    reopen_on_newer_version(marta, compra).await;
    assert_eq!(page_of(marta, compra).await, "<h1>Llista</h1>");

    let old = marta.tools.invite_code(compra).await.unwrap().unwrap();
    let new = until("the relay lets Joan reset the link", async || {
        joan.tools.reset_invite_link(compra).await.ok()
    })
    .await;
    assert_ne!(new, old);
    assert_eq!(marta.tools.invite_code(compra).await.unwrap(), Some(new));
    both.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn who_the_authors_are_is_shown_before_joining_and_follows_what_they_change() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = marta.another_device(&relay).await;
    marta.set_name("Marta").await;
    let avatar = |jpeg: &[u8]| AvatarChange::Replaced {
        jpeg_base64: serde_json::to_value(Base64(jpeg.to_vec()))
            .unwrap()
            .as_str()
            .unwrap()
            .to_string(),
    };
    let saving = marta.tools.save_identity("Marta", avatar(b"at home"));
    saving.await.unwrap();
    let compra = marta.create(shopping_list()).await;
    let unshared = marta.tools.tool_authors(compra).await.unwrap();
    assert_eq!(unshared.authors[0].name, None);

    let code = marta.tools.invite_code(compra).await.unwrap().unwrap();
    let OpenedInvite::ToJoin(tool) = joan.tools.open_invite(code).await.unwrap() else {
        panic!("Joan was not invited");
    };
    let [by] = tool.published_by() else {
        panic!("it has one author: {:?}", tool.published_by());
    };
    assert_eq!(by.name, "Marta");
    assert_eq!(by.avatar_jpeg.as_deref(), Some(&b"at home"[..]));
    joan.tools.install(tool).await.unwrap();

    let saving = marta
        .tools
        .save_identity("Marta Puig", avatar(b"by the sea"));
    saving.await.unwrap();
    let shown = until("Joan sees her as she is now", async || {
        let_sync(&joan, compra).await;
        let known = joan.tools.tool_authors(compra).await.unwrap();
        let [marta] = &known.authors[..] else {
            return None;
        };
        let avatar = marta
            .avatar
            .filter(|_| marta.name.as_deref() == Some("Marta Puig"))?;
        joan.tools.author_avatar_jpeg(avatar).await
    })
    .await;
    assert_eq!(shown.0, b"by the sea");
    for device in [marta, joan] {
        device.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_authors_are_told_of_two_versions_to_merge_and_everyone_moves_to_the_merged_one() {
    let both = Box::pin(MartaAndJoan::with_both_authors()).await;
    let (marta, joan, compra) = (&both.marta, &both.joan, both.compra);
    let pere = marta.another_device(&both.relay).await;
    let peres = pere.install_shared(marta.share(compra).await).await;
    let mut martas_changes = Box::pin(marta.tools.changes());

    marta.tools.close_and_wait(compra).await;
    joan.tools.close_and_wait(compra).await;
    // Neither hears of the other's before publishing.
    both.relay.delay_listing_changes(Duration::from_secs(5));
    let red = shopping_list().ui("red.css", "h1 { color: red }");
    let blue = shopping_list().ui("blue.css", "h1 { color: blue }");
    let publishing = marta.tools.publish_new_version(compra, red.bundle());
    publishing.await.unwrap();
    let publishing = joan.tools.publish_new_version(compra, blue.bundle());
    publishing.await.unwrap();
    both.relay.delay_listing_changes(Duration::ZERO);

    let has_versions_to_merge = async |device: &Device, tool_id: ToolId| {
        let installed = device.tools.installed_tools().await;
        let tool = installed.into_iter().find(|tool| tool.id == tool_id);
        tool.unwrap().has_versions_to_merge
    };
    for device in [marta, joan] {
        until(
            "the author is told there are versions to merge",
            async || {
                let_sync(device, compra).await;
                has_versions_to_merge(device, compra).await.then_some(())
            },
        )
        .await;
    }
    wait_for_changes(&mut martas_changes, &[ToolsChange::InstalledTools]).await;
    reopen_on_newer_version(&pere, peres).await;
    assert!(!has_versions_to_merge(&pere, peres).await);
    let martas = record(marta, compra).bundle_hash;
    marta.tools.move_to_newest_version(compra).await.unwrap();
    assert_eq!(record(marta, compra).bundle_hash, martas);

    let (other, bundles) = joan.tools.versions_to_merge(compra).await.unwrap();
    let mine = joan.tools.compiled_tool(compra).await.unwrap();
    let merged = tool_editor::merge(&bundles.merge_base, mine.bundle(), &bundles.other);
    assert!(merged.conflicts.is_empty());
    let merging = joan.tools.publish_merge(compra, other, merged.files);
    let newest = merging.await.unwrap();
    assert!(!has_versions_to_merge(joan, compra).await);
    joan.tools.close_and_wait(compra).await;

    assert_eq!(reopen_on_newer_version(marta, compra).await, newest);
    until("who is no author moves to it too", async || {
        let moved_to = reopen_on_newer_version(&pere, peres).await;
        (moved_to == newest).then_some(())
    })
    .await;
    let tool = marta.tools.compiled_tool(compra).await.unwrap();
    assert!(tool.ui_file("red.css").is_some() && tool.ui_file("blue.css").is_some());
    assert!(!has_versions_to_merge(marta, compra).await);
    both.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn who_made_it_may_leave_it_to_the_others() {
    let both = Box::pin(MartaAndJoan::with_both_authors()).await;
    let (marta, joan, compra) = (&both.marta, &both.joan, both.compra);
    let leaving = marta.tools.remove_author(compra, marta.author());
    leaving.await.unwrap();
    assert!(!marta.tools.tool_info(compra).await.unwrap().is_author);
    marta.tools.close_and_wait(compra).await;
    both.until_authors(joan, 1).await;
    let leaving = joan.tools.remove_author(compra, joan.author()).await;
    assert!(matches!(leaving, Err(ToolsRuntimeError::Refused(_))));
    let publishing = marta.tools.publish_new_version(compra, restyled().bundle());
    assert!(publishing.await.is_err());
    both.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_author_is_told_once_of_who_wants_to_be_one_and_is_pushed_what_they_ask() {
    let both = Box::pin(MartaAndJoan::new()).await;
    let (marta, joan, compra) = (&both.marta, &both.joan, both.compra);
    let is_pushed_requests = async |device: &Device| {
        let tool = device.tools.compiled_tool(compra).await.unwrap();
        let followed = device.tools.followed_topics().await.unwrap();
        followed[&tool.network_id()].contains(&tool.versions_topic_id())
    };
    assert!(is_pushed_requests(marta).await);
    assert!(!is_pushed_requests(joan).await);

    let_sync(marta, compra).await;
    joan.tools.ask_to_be_author(compra).await.unwrap();
    let hash = both.until_marta_is_asked().await.hash;
    let asked = RequestNews::WantsToBeAuthor {
        hash,
        name: "Joan".to_string(),
    };
    assert_eq!(marta.request_news(), std::slice::from_ref(&asked));
    assert_eq!(joan.request_news(), []);
    let asked_of = async |device: &Device| {
        let tool = device.tools.compiled_tool(compra).await.unwrap();
        let asking = device.tools.with_node(tool, async |node| {
            node.request_to_answer_once_valid(hash).await.unwrap()
        });
        asking.await.unwrap()
    };
    assert_eq!(asked_of(marta).await, Some(asked));
    assert_eq!(asked_of(joan).await, None);

    let told = joan.tools.followed_topics_may_have_changed();
    marta.tools.accept_author(compra, hash).await.unwrap();
    both.until_authors(joan, 2).await;
    assert!(told.has_changed().unwrap());
    assert!(is_pushed_requests(joan).await);
    assert_eq!(asked_of(marta).await, None);
    assert_eq!(marta.request_news(), []);
    both.close().await;
}
