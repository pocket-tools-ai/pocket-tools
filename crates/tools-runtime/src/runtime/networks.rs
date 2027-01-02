use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tokio::{
    sync::{broadcast::error::RecvError, watch},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;
use tool::{Notification, OpHash, Tool, ToolId, queries_and_mutations::ReadByQuery};
use tool_node::{ChangeRequestNews, NewestVersionCheck, NodeEvent, ToolNode, ToolNodeConfig};
use tool_store::StoreEvent;

use super::{ToolsRuntime, ToolsRuntimeError, locked};

const DELIVERY_LIMIT: Duration = Duration::from_secs(30);
const EXIT_LIMIT: Duration = Duration::from_secs(3);
const KEPT_OPEN_AFTER: Duration = Duration::from_secs(10);

pub struct ToolEvent {
    pub tool_id: ToolId,
    pub kind: ToolEventKind,
}

pub enum ToolEventKind {
    Node(NodeEvent),
    /// For an operation someone else wrote. Only whoever shows it records it as
    /// shown, or a push's handler would take it for shown when nobody saw it.
    Notification {
        hash: OpHash,
        notification: Notification,
    },
    ChangeRequestNews(ChangeRequestNews),
    /// Something that a query its page follows read in another tool changed.
    FollowedQueryOutdated {
        followed_as: String,
    },
}

// Each network is locked on its own: opening one, or waiting for one to
// close, holds up no other tool.
type Slot = Arc<tokio::sync::Mutex<Network>>;

#[derive(Default)]
struct Network {
    open: Option<OpenNetwork>,
    /// Kept as the node closes and opens again on another version.
    is_open_by_person: bool,
    /// Live queries of other tools that read it. They keep it open, and hold up
    /// nothing that closes it for another reason.
    followers_count: usize,
    /// Its databases are in use until this is done.
    closing_in_background: Option<ClosingInBackground>,
}

struct ClosingInBackground {
    /// Gives the network back, still open, if delivering was stopped.
    closing: JoinHandle<Option<OpenNetwork>>,
    stop_delivering: CancellationToken,
}

struct OpenNetwork {
    node: Arc<ToolNode>,
    tool: Arc<Tool>,
    work_count: Arc<watch::Sender<usize>>,
    /// No more work joins it: it closes once the work on it is done.
    closing: bool,
    listening: JoinHandle<()>,
}

impl OpenNetwork {
    fn runs(&self, tool: &Arc<Tool>) -> bool {
        Arc::ptr_eq(&self.tool, tool) || self.tool == *tool
    }

    fn has_no_work(&self) -> bool {
        *self.work_count.borrow() == 0
    }

    async fn close(self, followed_topics_may_have_changed: &watch::Sender<()>) {
        self.node.close().await;
        // Only now: until it closes, it may still hear of change requests.
        self.listening.abort();
        followed_topics_may_have_changed.send_replace(());
    }
}

fn read_changed_by(event: &NodeEvent) -> Option<ReadByQuery> {
    match event {
        NodeEvent::Store(StoreEvent::LogGrew(grown)) => Some(ReadByQuery::Topic {
            topic_id: grown.topic_id,
        }),
        NodeEvent::MembersChanged(topic_id) => Some(ReadByQuery::Members {
            topic_id: *topic_id,
        }),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct Networks(Mutex<HashMap<ToolId, Slot>>);

impl Networks {
    fn slot(&self, tool_id: ToolId) -> Slot {
        locked(&self.0).entry(tool_id).or_default().clone()
    }

    fn all(&self) -> Vec<Slot> {
        locked(&self.0).values().cloned().collect()
    }
}

enum Holder {
    Person,
    Work,
}

/// A tool's node, open at least until this is dropped.
pub(super) struct HeldNode {
    /// The version it runs.
    pub(super) tool: Arc<Tool>,
    pub(super) node: Arc<ToolNode>,
    _work: Option<WorkInProgress>,
}

/// Keeps a tool's network open while a live query of another reads it, and a
/// little after: whoever changes page often comes back.
pub(super) struct KeptOpen {
    tools: ToolsRuntime,
    tool_id: ToolId,
}

impl Drop for KeptOpen {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (tools, tool_id) = (self.tools.clone(), self.tool_id);
        runtime.spawn(async move {
            tokio::time::sleep(KEPT_OPEN_AFTER).await;
            tools.networks.slot(tool_id).lock().await.followers_count -= 1;
            tools.close_if_unused(tool_id).await;
        });
    }
}

// On drop, so work that fails or panics lets go of the network too.
struct WorkInProgress {
    tools: ToolsRuntime,
    tool_id: ToolId,
    count: Arc<watch::Sender<usize>>,
}

impl Drop for WorkInProgress {
    fn drop(&mut self) {
        let mut last = false;
        self.count.send_modify(|count| {
            *count -= 1;
            last = *count == 0;
        });
        if !last {
            return;
        }
        // The runtime is gone only as the program ends, which closes the rest.
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (tools, tool_id) = (self.tools.clone(), self.tool_id);
        runtime.spawn(async move { tools.close_if_unused(tool_id).await });
    }
}

impl ToolsRuntime {
    pub async fn open(&self, tool_id: ToolId) -> Result<Arc<ToolNode>, ToolsRuntimeError> {
        // Not while the tool's files or record are changing: it would open
        // the version being replaced.
        let _changing = self.changing.lock().await;
        let tool = self.compiled_tool(tool_id).await?;
        let (node, _) = self.open_node_for(&tool, Holder::Person).await?;
        Ok(node)
    }

    /// Does nothing unless that version has reached this device and is sound.
    pub async fn move_to_newest_version(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.tool_record(tool_id)?;
        let running = self.tool_to_edit(tool_id).await?.tool;
        let update = self.with_node(running, async |node| {
            let checked = node.versions().check_newest_version(record.bundle_hash);
            let checked = checked.await?;
            self.refresh_known_versions(node).await?;
            Ok::<_, ToolsRuntimeError>(checked)
        });
        let newest = match update.await?? {
            NewestVersionCheck::Ready { tool, .. } => tool,
            NewestVersionCheck::Refused(reason) => {
                log::warn!("The newest version of {tool_id} is refused: {reason}");
                return Ok(());
            }
            NewestVersionCheck::UpToDate | NewestVersionCheck::BundleNotArrivedYet => return Ok(()),
        };
        self.set_installed_version(newest).await?;
        self.reopen_if_open(tool_id).await
    }

    /// For what goes on well enough on the version it runs.
    pub async fn try_to_move_to_newest_version(&self, tool_id: ToolId) {
        if let Err(error) = self.move_to_newest_version(tool_id).await {
            log::warn!("{tool_id} stays on the version it runs: {error}");
        }
    }

    /// On what it runs now, if the person has it open.
    pub(super) async fn reopen_if_open(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        if self.node_of_open_tool(tool_id).await.is_ok() {
            let running = self.compiled_tool(tool_id).await?;
            self.open_node_for(&running, Holder::Person).await?;
        }
        Ok(())
    }

    /// Opens the network for the occasion if the tool is closed.
    pub async fn with_node<T>(
        &self,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<T, ToolsRuntimeError> {
        let (node, _work) = self.open_node_for(&tool, Holder::Work).await?;
        Ok(work(&node).await)
    }

    /// None if the network is not open by `deadline`.
    pub(super) async fn with_node_by<T>(
        &self,
        deadline: Instant,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<Option<T>, ToolsRuntimeError> {
        match self.hold_node_by(deadline, tool).await? {
            Some(held) => Ok(Some(work(&held.node).await)),
            None => Ok(None),
        }
    }

    /// None if the network is not open by `deadline`.
    pub(super) async fn hold_node_by(
        &self,
        deadline: Instant,
        tool: Arc<Tool>,
    ) -> Result<Option<HeldNode>, ToolsRuntimeError> {
        // On its own: given up halfway, it would leave the network's
        // databases in use with nobody knowing.
        let tools = self.clone();
        let opened_for = tool.clone();
        let opening =
            tokio::spawn(async move { tools.open_node_for(&opened_for, Holder::Work).await });
        let Ok(opened) = tokio::time::timeout_at(deadline.into(), opening).await else {
            return Ok(None);
        };
        let (node, _work) =
            opened.map_err(|error| ToolsRuntimeError::Io(io::Error::other(error)))??;
        Ok(Some(HeldNode { tool, node, _work }))
    }

    pub(super) async fn keep_open(&self, tool_id: ToolId) -> KeptOpen {
        self.networks.slot(tool_id).lock().await.followers_count += 1;
        KeptOpen {
            tools: self.clone(),
            tool_id,
        }
    }

    #[cfg(test)]
    pub(super) async fn is_kept_open(&self, tool_id: ToolId) -> bool {
        let slot = self.networks.slot(tool_id);
        let it = slot.lock().await;
        it.followers_count > 0 && it.open.is_some()
    }

    /// `WorkInProgress` holds it open until dropped. A node open on other files
    /// closes first, once the work on it is done.
    async fn open_node_for(
        &self,
        tool: &Arc<Tool>,
        holder: Holder,
    ) -> Result<(Arc<ToolNode>, Option<WorkInProgress>), ToolsRuntimeError> {
        let tool_id = tool.id();
        let slot = self.networks.slot(tool_id);
        loop {
            let mut guard = slot.lock().await;
            let it = &mut *guard;
            match &mut it.open {
                Some(open) if !open.closing && open.runs(tool) => {
                    let work = match holder {
                        Holder::Person => {
                            it.is_open_by_person = true;
                            None
                        }
                        Holder::Work => {
                            open.work_count.send_modify(|count| *count += 1);
                            Some(WorkInProgress {
                                tools: self.clone(),
                                tool_id,
                                count: open.work_count.clone(),
                            })
                        }
                    };
                    return Ok((open.node.clone(), work));
                }
                Some(open) => {
                    open.closing = true;
                    let mut work_count = open.work_count.subscribe();
                    drop(guard);
                    let _ = work_count.wait_for(|count| *count == 0).await;
                    let mut it = slot.lock().await;
                    // Whoever got here first may have closed it already.
                    if it.open.as_ref().is_some_and(|open| open.closing) {
                        self.deliver_and_close_in_background(&mut it);
                    }
                }
                None => {
                    if let Some(closing_in_background) = it.closing_in_background.take() {
                        closing_in_background.stop_delivering.cancel();
                        if let Ok(Some(mut still_open)) = closing_in_background.closing.await {
                            // Closing can take seconds, when someone it was
                            // connected to is gone.
                            if still_open.runs(tool) {
                                still_open.closing = false;
                                it.open = Some(still_open);
                                continue;
                            }
                            // What it had left to deliver goes the next time.
                            still_open
                                .close(&self.followed_topics_may_have_changed)
                                .await;
                        }
                    }
                    let dir = self.data_folder.network_dir(tool.network_id())?;
                    let credentials = self.data_folder.credentials()?;
                    let opening = ToolNode::open(ToolNodeConfig {
                        tool: tool.clone(),
                        credentials,
                        blobs: self.blobs.clone(),
                        relays: self.relays.clone(),
                        iroh_relay: self.iroh_relay.clone(),
                        dir,
                    });
                    // Boxed: it is a large future, polled deep in whatever needs the
                    // network.
                    let node = Arc::new(Box::pin(opening).await?);
                    it.open = Some(OpenNetwork {
                        listening: self.listen_to(&node),
                        node,
                        tool: tool.clone(),
                        work_count: Arc::new(watch::Sender::new(0)),
                        closing: false,
                    });
                }
            }
        }
    }

    /// Only of a tool the person has open.
    pub async fn node_of_open_tool(
        &self,
        tool_id: ToolId,
    ) -> Result<Arc<ToolNode>, ToolsRuntimeError> {
        let slot = self.networks.slot(tool_id);
        let it = slot.lock().await;
        let node = it.open.as_ref().filter(|_| it.is_open_by_person);
        let node = node.map(|open| open.node.clone());
        node.ok_or(ToolsRuntimeError::NotOpen(tool_id))
    }

    pub async fn close(&self, tool_id: ToolId) {
        // Not while it opens, which would hold it again.
        let _changing = self.changing.lock().await;
        self.networks.slot(tool_id).lock().await.is_open_by_person = false;
        self.close_external_pages(tool_id);
        self.unfollow_queries_of(tool_id);
        self.close_if_unused(tool_id).await;
    }

    /// Afterwards nothing uses its databases.
    pub async fn close_and_wait(&self, tool_id: ToolId) {
        let slot = self.networks.slot(tool_id);
        let mut it = slot.lock().await;
        it.is_open_by_person = false;
        if let Some(open) = &mut it.open {
            open.closing = true;
            let mut work_count = open.work_count.subscribe();
            drop(it);
            let _ = work_count.wait_for(|count| *count == 0).await;
            it = slot.lock().await;
        }
        if it.open.as_ref().is_some_and(|open| open.closing) {
            self.deliver_and_close_in_background(&mut it);
        }
        if let Some(closing_in_background) = it.closing_in_background.take() {
            let _ = closing_in_background.closing.await;
        }
    }

    pub(super) async fn close_all(&self) {
        let mut closing_in_background = Vec::new();
        for slot in self.networks.all() {
            let mut it = slot.lock().await;
            it.is_open_by_person = false;
            if it.open.as_ref().is_some_and(OpenNetwork::has_no_work) {
                self.deliver_and_close_in_background(&mut it);
            }
            closing_in_background.extend(
                it.closing_in_background
                    .take()
                    .map(|closing_in_background| closing_in_background.closing),
            );
        }
        let all_left = futures::future::join_all(closing_in_background);
        if tokio::time::timeout(EXIT_LIMIT, all_left).await.is_err() {
            log::warn!("Some tools had not delivered what they published before shutting down");
        }
    }

    async fn close_if_unused(&self, tool_id: ToolId) {
        let slot = self.networks.slot(tool_id);
        let mut it = slot.lock().await;
        if !it.is_open_by_person
            && it.followers_count == 0
            && it.open.as_ref().is_some_and(OpenNetwork::has_no_work)
        {
            self.deliver_and_close_in_background(&mut it);
        }
    }

    fn deliver_and_close_in_background(&self, network: &mut Network) {
        let Some(open) = network.open.take() else {
            return;
        };
        let has_relay = self.relays.is_some();
        let followed_topics_may_have_changed = self.followed_topics_may_have_changed.clone();
        let stop_delivering = CancellationToken::new();
        let delivery_stopped = stop_delivering.clone();
        let closing = tokio::spawn(async move {
            if has_relay {
                tokio::select! {
                    () = open.node.wait_until_relay_has_everything(DELIVERY_LIMIT) => {}
                    () = delivery_stopped.cancelled() => return Some(open),
                }
            }
            open.close(&followed_topics_may_have_changed).await;
            None
        });
        network.closing_in_background = Some(ClosingInBackground {
            closing,
            stop_delivering,
        });
    }

    fn listen_to(&self, node: &Arc<ToolNode>) -> JoinHandle<()> {
        let tool_id = node.tool().id();
        // Listening before the first read, so nothing in between is missed.
        let mut events = node.events();
        let mut arrivals = node.blobs().arrived();
        let mut open_topics = node.open_topics();
        let (tools, node) = (self.clone(), node.clone());
        tokio::spawn(async move {
            // What the node has already is read first; what its logs have
            // already was told before.
            let mut versions_topic_changed = true;
            let mut new_events = Vec::new();
            let mut lengths = HashMap::new();
            for told in node.events_to_catch_up().unwrap_or_default() {
                if let NodeEvent::Store(StoreEvent::LogGrew(grown)) = told {
                    lengths.insert((grown.topic_id, grown.log.log_id), grown.log.length);
                }
            }
            loop {
                if versions_topic_changed {
                    let listed = tools.refresh_known_versions(&node).await;
                    if let Err(error) = listed {
                        log::warn!("The versions of {tool_id} can't be read: {error}");
                        return;
                    }
                }
                for event in new_events {
                    if let NodeEvent::Store(StoreEvent::LogGrew(grown)) = &event {
                        let log = (grown.topic_id, grown.log.log_id);
                        let known = lengths.insert(log, grown.log.length).unwrap_or(0);
                        match node.notifications(grown, known, &tools.preferred_languages()) {
                            Ok(shown) => {
                                for (hash, notification) in shown {
                                    let kind = ToolEventKind::Notification { hash, notification };
                                    let _ = tools.tool_events.send(ToolEvent { tool_id, kind });
                                }
                            }
                            Err(error) => log::warn!("{tool_id} can't notify: {error}"),
                        }
                    }
                    if let Some(changed) = read_changed_by(&event) {
                        tools.tell_followers(tool_id, changed);
                    }
                    // Nobody may be showing tools, as in tests.
                    let kind = ToolEventKind::Node(event);
                    let _ = tools.tool_events.send(ToolEvent { tool_id, kind });
                }
                let event = tokio::select! {
                    event = events.recv() => event,
                    // A change request's bundle may be here now.
                    arrival = arrivals.recv() => {
                        if let Err(RecvError::Closed) = arrival {
                            return;
                        }
                        (new_events, versions_topic_changed) = (Vec::new(), true);
                        continue;
                    }
                    Ok(()) = open_topics.changed() => {
                        tools.tell_followers(tool_id, ReadByQuery::ListOfTopics);
                        tools.followed_topics_may_have_changed.send_replace(());
                        (new_events, versions_topic_changed) = (Vec::new(), false);
                        continue;
                    }
                };
                (new_events, versions_topic_changed) = match event {
                    Ok(event) => {
                        let of_the_versions_topic = matches!(
                            event,
                            NodeEvent::Store(
                                StoreEvent::VersionPublished(_)
                                    | StoreEvent::AuthorsChanged
                                    | StoreEvent::ChangeRequested(_)
                                    | StoreEvent::ChangeRequestDeclined { .. }
                                    | StoreEvent::ChangeRequestWithdrawn { .. }
                            )
                        );
                        (vec![event], of_the_versions_topic)
                    }
                    // Some went unheard: what can be said again is, and the
                    // versions topic is read again.
                    Err(RecvError::Lagged(_)) => match node.events_to_catch_up() {
                        Ok(instead) => (instead, true),
                        Err(error) => {
                            log::warn!("The logs of {tool_id} can't be read: {error}");
                            return;
                        }
                    },
                    Err(RecvError::Closed) => return,
                };
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use tokio::sync::oneshot;
    use tool::ToolId;

    use crate::testing::{Device, MemRelay, shopping_list};

    #[tokio::test(flavor = "multi_thread")]
    async fn the_app_works_on_a_tools_network_open_or_closed() {
        let relay = MemRelay::default();
        let device = Device::new(&relay).await;
        let compra = device.create(shopping_list()).await;
        let mercat = device.create(shopping_list()).await;
        let first = device.tools.open(compra).await.unwrap();
        let second = device.tools.open(mercat).await.unwrap();
        assert!(!Arc::ptr_eq(&first, &second));

        let tool = device.tools.compiled_tool(compra).await.unwrap();
        let on_the_open_node = device
            .tools
            .with_node(tool.clone(), async |node| std::ptr::eq(node, &*first))
            .await
            .unwrap();
        assert!(on_the_open_node);
        assert!(device.tools.node_of_open_tool(compra).await.is_ok());

        device.tools.close(compra).await;
        assert!(device.tools.node_of_open_tool(compra).await.is_err());
        let versions = device
            .tools
            .with_node(tool, async |node| {
                node.versions().list_versions().unwrap().len()
            })
            .await
            .unwrap();
        assert_eq!(versions, 1);
        assert!(device.tools.node_of_open_tool(compra).await.is_err());
        device.tools.close(mercat).await;
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_tool_left_and_opened_again_before_it_synced_keeps_its_node() {
        let relay = MemRelay::default();
        let device = Device::new(&relay).await;
        let compra = device.create(shopping_list()).await;
        device.tools.close_and_wait(compra).await;

        relay.delay_listing_changes(Duration::from_secs(2));
        let left = device.tools.open(compra).await.unwrap();
        device.tools.close(compra).await;
        assert!(device.tools.node_of_open_tool(compra).await.is_err());
        let opened_again = device.tools.open(compra).await.unwrap();
        assert!(Arc::ptr_eq(&left, &opened_again));
        let synced = opened_again.wait_until_versions_synced_with_relay();
        tokio::time::timeout(Duration::from_secs(10), synced)
            .await
            .expect("it goes on syncing");
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_topic_followed_in_an_open_tool_is_told_before_it_closes() {
        let relay = MemRelay::default();
        let device = Device::new(&relay).await;
        let compra = device.create(shopping_list()).await;
        let node = device.tools.open(compra).await.unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let mut told = device.tools.followed_topics_may_have_changed();

        let topic = node
            .subscribe_to_open_topic("items", "sopar")
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), told.changed())
            .await
            .expect("it is told while the tool is open")
            .unwrap();
        let followed = device.tools.followed_topics().unwrap();
        assert!(
            followed[&device.tools.tool_record(compra).unwrap().network_id].contains(&topic.id())
        );
        device.close().await;
    }

    async fn working_on(device: &Device, tool_id: ToolId) -> oneshot::Sender<()> {
        let tool = device.tools.compiled_tool(tool_id).await.unwrap();
        let (end, ended) = oneshot::channel::<()>();
        let (started, has_started) = oneshot::channel();
        let tools = device.tools.clone();
        tokio::spawn(async move {
            let work = async |_: &tool_node::ToolNode| {
                let _ = started.send(());
                let _ = ended.await;
            };
            tools.with_node(tool, work).await.unwrap();
        });
        has_started.await.unwrap();
        end
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_tool_opens_on_its_new_version_once_the_work_on_the_old_one_is_done() {
        let relay = MemRelay::default();
        let device = Device::new(&relay).await;
        let compra = device.create(shopping_list()).await;
        let end = working_on(&device, compra).await;
        let renamed = shopping_list().ui("index.html", "<h1>Mercat</h1>");
        device
            .tools
            .publish_new_version(compra, renamed.bundle())
            .await
            .unwrap();

        let tools = device.tools.clone();
        let opening = tokio::spawn(async move { tools.open(compra).await.unwrap() });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!opening.is_finished());
        end.send(()).unwrap();
        let node = opening.await.unwrap();
        assert_eq!(
            node.tool().ui_file("index.html").unwrap(),
            b"<h1>Mercat</h1>"
        );
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_tool_is_removed_once_the_work_on_it_is_done() {
        let relay = MemRelay::default();
        let device = Device::new(&relay).await;
        let compra = device.create(shopping_list()).await;
        let end = working_on(&device, compra).await;

        let tools = device.tools.clone();
        let removing = tokio::spawn(async move { tools.uninstall(compra).await.unwrap() });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!removing.is_finished());
        end.send(()).unwrap();
        removing.await.unwrap();
        assert!(device.tools.installed_tools().await.is_empty());
        device.close().await;
    }
}
