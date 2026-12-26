//! Keeps the relay pushing this device what is written in every topic it
//! follows, in every installed tool, open or not: the relay wakes a device
//! only for the topics it said.

use std::{collections::HashMap, time::Duration};

use futures::StreamExt;
use supabase_relay::Supabase;
use tool::{ToolId, TopicId};

use tools_runtime::ToolsRuntime;

/// Opening and closing tools comes in bursts: one pass after it settles.
const SETTLE: Duration = Duration::from_millis(500);
const SHORTEST_RETRY: Duration = Duration::from_secs(2);
const LONGEST_RETRY: Duration = Duration::from_secs(5 * 60);

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Never ends while the tools are there. Again whenever a tool is
/// installed, removed or changes, and whenever one closes, which may have
/// followed new topics while it ran.
pub async fn keep_followed_topics_pushed(tools: ToolsRuntime, supabase: Supabase) {
    let mut changes = Box::pin(tools.changes());
    let mut nodes_closed = tools.nodes_closed();
    let mut told = None;
    let mut retry = SHORTEST_RETRY;
    loop {
        let retrying = match send_followed_topics(&tools, &supabase, &mut told).await {
            Ok(()) => {
                retry = SHORTEST_RETRY;
                None
            }
            Err(error) => {
                log::warn!("The relay could not be told which topics to push: {error}");
                let waiting = retry;
                retry = (retry * 2).min(LONGEST_RETRY);
                Some(waiting)
            }
        };
        tokio::select! {
            changed = changes.next() => if changed.is_none() { return },
            closed = nodes_closed.changed() => if closed.is_err() { return },
            () = sleep_if(retrying) => {}
        }
        tokio::time::sleep(SETTLE).await;
    }
}

async fn sleep_if(retrying: Option<Duration>) {
    match retrying {
        Some(wait) => tokio::time::sleep(wait).await,
        None => std::future::pending().await,
    }
}

/// Tells the relay the topics followed in every tool, unless it was told
/// them as they are: the first time replaces whatever it kept from before,
/// in tools no longer here too.
async fn send_followed_topics(
    tools: &ToolsRuntime,
    supabase: &Supabase,
    told: &mut Option<HashMap<ToolId, Vec<TopicId>>>,
) -> Result<(), Error> {
    let followed = tools.followed_topics()?;
    if told.as_ref() == Some(&followed) {
        return Ok(());
    }
    supabase.set_push_subscriptions(&followed).await?;
    let topics: usize = followed.values().map(Vec::len).sum();
    log::info!(
        "The relay pushes {topics} topics of {} tools",
        followed.len()
    );
    *told = Some(followed);
    Ok(())
}
