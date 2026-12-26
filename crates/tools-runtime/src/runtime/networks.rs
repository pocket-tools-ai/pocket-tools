//! The networks of the tools open right now. A network's node runs while its
//! tool is open (and briefly after, to deliver); closed tools catch up
//! through the relay when opened.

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
use tool::{Notification, OpHash, Tool, ToolId};
use tool_node::{NewestVersionCheck, NodeEvent, ToolNode, ToolNodeConfig};
use tool_store::StoreEvent;

use super::{ToolsRuntime, ToolsRuntimeError, locked};

/// How long a closed tool's node may keep running to hand what this device
/// published to the relay.
const DELIVERY_LIMIT: Duration = Duration::from_secs(30);
/// How long shutting down waits for the networks it lets go.
const EXIT_LIMIT: Duration = Duration::from_secs(3);

/// Something that happened in the network of an open tool.
pub struct ToolEvent {
    pub tool_id: ToolId,
    pub kind: ToolEventKind,
}

pub enum ToolEventKind {
    Node(NodeEvent),
    /// For an operation someone else wrote, as the tool's notification shows
    /// it. Recorded as shown only by whoever shows it: a push's handler, with
    /// nobody there to show what a tool's network says, is not beaten to it.
    Notification {
        hash: OpHash,
        notification: Notification,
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
    /// Handing what it published to the relay before closing: its databases
    /// are in use until it has.
    closing_in_background: Option<ClosingInBackground>,
}

struct ClosingInBackground {
    closing: JoinHandle<()>,
    /// Someone waits for its databases: what is left to hand over goes the
    /// next time.
    stop_delivering: CancellationToken,
}

struct OpenNetwork {
    node: Arc<ToolNode>,
    tool: Arc<Tool>,
    /// How many pieces of work use it now.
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
}

/// Keyed by network, which is also the tool: a network is one tool's.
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

/// Who keeps a network running.
enum Holder {
    /// The person, who has the tool open, until they close it.
    Person,
    /// A piece of the runtime's own work, or its user's, until it is done.
    Work,
}

// However the work ends, done, failed, dropped or panicking, it holds the
// network no more.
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
    /// Starts the network of the tool's data, on the version the tool runs; it
    /// runs until the tool is closed.
    pub async fn open(&self, tool_id: ToolId) -> Result<Arc<ToolNode>, ToolsRuntimeError> {
        // Not while the tool's files or record are changing: it would open
        // the version being replaced.
        let _changing = self.changing.lock().await;
        let tool = self.compiled_tool(tool_id).await?;
        let (node, _) = self.open_node_for(&tool, Holder::Person).await?;
        Ok(node)
    }

    /// Moves the tool to its author's newest version, if it reached this
    /// device and is sound. If the tool is open its network starts again on
    /// that version, and the node it had closes.
    pub async fn move_to_newest_version(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.tool_record(tool_id)?;
        let running = self.compiled_tool(tool_id).await?;
        let update = self.with_node(running, async |node| {
            node.versions()
                .check_newest_version(record.bundle_hash)
                .await
        });
        let (newer, bundle) = match update.await?? {
            NewestVersionCheck::Ready { tool, bundle } => (tool, bundle),
            NewestVersionCheck::Refused(reason) => {
                log::warn!("The newest version of {tool_id} is refused: {reason}");
                return Ok(());
            }
            NewestVersionCheck::UpToDate | NewestVersionCheck::BundleNotArrivedYet => return Ok(()),
        };
        self.move_to(record, newer.clone(), bundle).await?;
        if self.node(tool_id).await.is_ok() {
            self.open_node_for(&newer, Holder::Person).await?;
        }
        Ok(())
    }

    /// Runs `work` on the node of `tool`'s network: the one that is open if
    /// the tool is, or one opened for the occasion, which then delivers what
    /// it published and closes.
    pub async fn with_node<T>(
        &self,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<T, ToolsRuntimeError> {
        let (node, _work) = self.open_node_for(&tool, Holder::Work).await?;
        Ok(work(&node).await)
    }

    /// As `with_node`, or nothing if the network is not open by `deadline`.
    pub(super) async fn with_node_by<T>(
        &self,
        deadline: Instant,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<Option<T>, ToolsRuntimeError> {
        // On its own: given up halfway, it would leave the network's
        // databases in use with nobody knowing.
        let tools = self.clone();
        let opening = tokio::spawn(async move { tools.open_node_for(&tool, Holder::Work).await });
        let Ok(opened) = tokio::time::timeout_at(deadline.into(), opening).await else {
            return Ok(None);
        };
        let (node, _work) =
            opened.map_err(|error| ToolsRuntimeError::Io(io::Error::other(error)))??;
        Ok(Some(work(&node).await))
    }

    /// The node of `tool`'s network, opened if it was not, and held open by
    /// `holder`: work holds it until what this gives for it is dropped. One
    /// open on other files closes first, once the work on it is done.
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
                        let _ = closing_in_background.closing.await;
                    }
                    let dir = self.data_folder.network_dir(tool_id)?;
                    let credentials = self.data_folder.credentials()?;
                    let opening = ToolNode::open(ToolNodeConfig {
                        tool: tool.clone(),
                        credentials,
                        blobs: self.blobs.clone(),
                        relays: self.relays.clone(),
                        iroh_relay: self.iroh_relay.clone(),
                        dir,
                    });
                    let node = Arc::new(opening.await?);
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

    /// The node of a tool the person has open.
    pub async fn node(&self, tool_id: ToolId) -> Result<Arc<ToolNode>, ToolsRuntimeError> {
        let slot = self.networks.slot(tool_id);
        let it = slot.lock().await;
        let node = it.open.as_ref().filter(|_| it.is_open_by_person);
        let node = node.map(|open| open.node.clone());
        node.ok_or(ToolsRuntimeError::NotOpen(tool_id))
    }

    /// The person closed the tool: its network is let go.
    pub async fn close(&self, tool_id: ToolId) {
        // Not while it opens, which would hold it again.
        let _changing = self.changing.lock().await;
        self.networks.slot(tool_id).lock().await.is_open_by_person = false;
        self.close_if_unused(tool_id).await;
    }

    /// Closes the tool's network once the work on it is done, and waits
    /// until its node has delivered and closed: then nothing uses its
    /// databases.
    pub(super) async fn close_and_wait(&self, tool_id: ToolId) {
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

    /// Every network nothing works on is let go, and
    /// waited for a little while it delivers.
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

    /// If neither the person nor any work holds the network open, its node
    /// delivers what is left in the background, then closes.
    async fn close_if_unused(&self, tool_id: ToolId) {
        let slot = self.networks.slot(tool_id);
        let mut it = slot.lock().await;
        if !it.is_open_by_person && it.open.as_ref().is_some_and(OpenNetwork::has_no_work) {
            self.deliver_and_close_in_background(&mut it);
        }
    }

    fn deliver_and_close_in_background(&self, network: &mut Network) {
        let Some(open) = network.open.take() else {
            return;
        };
        let has_relay = self.relays.is_some();
        let nodes_closed = self.nodes_closed.clone();
        let stop_delivering = CancellationToken::new();
        let delivery_stopped = stop_delivering.clone();
        let closing = tokio::spawn(async move {
            // Without a relay, there is nobody to deliver to.
            if has_relay {
                tokio::select! {
                    () = open.node.wait_until_relay_has_everything(DELIVERY_LIMIT) => {}
                    () = delivery_stopped.cancelled() => {}
                }
            }
            open.node.close().await;
            // Only now: until it closes, it may still hear of change requests.
            open.listening.abort();
            nodes_closed.send_replace(());
        });
        network.closing_in_background = Some(ClosingInBackground {
            closing,
            stop_delivering,
        });
    }

    /// Everything `node` says, from the one stream it has, until the task
    /// this gives is aborted, as its network closes: whoever shows the tool
    /// gets it all, and what it says of the tool's versions and change
    /// requests is kept.
    fn listen_to(&self, node: &Arc<ToolNode>) -> JoinHandle<()> {
        let tool_id = node.tool().id();
        // Listening before the first read, so nothing in between is missed.
        let mut events = node.events();
        let mut arrivals = node.blobs().arrived();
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
                        match node.notifications(grown, known) {
                            Ok(shown) => {
                                for (hash, notification) in shown {
                                    let kind = ToolEventKind::Notification { hash, notification };
                                    let _ = tools.tool_events.send(ToolEvent { tool_id, kind });
                                }
                            }
                            Err(error) => log::warn!("{tool_id} can't notify: {error}"),
                        }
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
                };
                (new_events, versions_topic_changed) = match event {
                    Ok(event) => {
                        let of_the_versions_topic = matches!(
                            event,
                            NodeEvent::Store(
                                StoreEvent::VersionPublished(_)
                                    | StoreEvent::ChangeRequested(_)
                                    | StoreEvent::ChangeRequestDeclined { .. }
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
        // Same files, two tools: each is its own, with its own data.
        let compra = device.create(shopping_list()).await;
        let mercat = device.create(shopping_list()).await;
        let first = device.tools.open(compra).await.unwrap();
        let second = device.tools.open(mercat).await.unwrap();
        assert!(!Arc::ptr_eq(&first, &second));

        // While the tool is open, with the node that runs for it.
        let tool = device.tools.compiled_tool(compra).await.unwrap();
        let on_the_open_node = device
            .tools
            .with_node(tool.clone(), async |node| std::ptr::eq(node, &*first))
            .await
            .unwrap();
        assert!(on_the_open_node);
        assert!(device.tools.node(compra).await.is_ok());

        // Once it is closed, with one opened for the occasion.
        device.tools.close(compra).await;
        assert!(device.tools.node(compra).await.is_err());
        let versions = device
            .tools
            .with_node(tool, async |node| {
                node.versions().list_versions().unwrap().len()
            })
            .await
            .unwrap();
        assert_eq!(versions, 1);
        assert!(device.tools.node(compra).await.is_err());
        device.tools.close(mercat).await;
        device.close().await;
    }

    /// Starts work on the tool's network that runs until it is told to end,
    /// and gives what ends it.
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
