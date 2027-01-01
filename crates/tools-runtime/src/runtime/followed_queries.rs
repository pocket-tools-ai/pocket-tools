//! What queries that pages follow read in other tools. Kept in memory only: a
//! page opened again runs its queries again.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use tool::{ToolId, queries_and_mutations::ReadByQuery};

use super::{
    ToolsRuntime, locked,
    networks::{KeptOpen, ToolEvent, ToolEventKind},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FollowedQueryId {
    /// Whose page follows it.
    pub(super) tool_id: ToolId,
    pub(super) followed_as: String,
}

#[derive(Default)]
pub(super) struct FollowedQuery(Mutex<ReadElsewhere>);

#[derive(Default)]
struct ReadElsewhere {
    /// Even if none answered: which ones do changes.
    calls_others: bool,
    reads: HashSet<(ToolId, ReadByQuery)>,
    kept_open: HashMap<ToolId, KeptOpen>,
}

#[derive(Default)]
pub(super) struct FollowedQueries(Mutex<HashMap<FollowedQueryId, Arc<FollowedQuery>>>);

impl FollowedQuery {
    /// Before it is read: a change in between is then told.
    pub(super) fn note(&self, tool_id: ToolId, read: ReadByQuery) {
        locked(&self.0).reads.insert((tool_id, read));
    }

    pub(super) fn note_it_calls_others(&self) {
        locked(&self.0).calls_others = true;
    }

    pub(super) async fn keep_open(&self, tools: &ToolsRuntime, tool_id: ToolId) {
        if locked(&self.0).kept_open.contains_key(&tool_id) {
            return;
        }
        let kept = tools.keep_open(tool_id).await;
        locked(&self.0).kept_open.insert(tool_id, kept);
    }
}

impl ToolsRuntime {
    /// For a run of it. What its last one read counts no more, but is kept open
    /// until this one, which most likely reads the same, lets go of it.
    pub(super) fn follow_query(&self, id: FollowedQueryId) -> (Arc<FollowedQuery>, impl Sized) {
        let following = Arc::<FollowedQuery>::default();
        let last = locked(&self.followed_queries.0).insert(id, following.clone());
        (following, last)
    }

    pub(super) fn unfollow_query(&self, id: &FollowedQueryId) {
        let _unfollowed = locked(&self.followed_queries.0).remove(id);
    }

    pub(super) fn unfollow_queries_of(&self, tool_id: ToolId) {
        locked(&self.followed_queries.0).retain(|id, _| id.tool_id != tool_id);
    }

    pub(super) fn tell_followers(&self, tool_id: ToolId, changed: ReadByQuery) {
        self.tell_followers_that(|followed| followed.reads.contains(&(tool_id, changed)));
    }

    /// For when a tool is installed, changes version or is deleted, or the person
    /// changes which ones may be called.
    pub(super) fn tell_followers_who_answers_changed(&self) {
        self.tell_followers_that(|followed| followed.calls_others);
    }

    fn tell_followers_that(&self, read_it: impl Fn(&ReadElsewhere) -> bool) {
        for (id, followed) in &*locked(&self.followed_queries.0) {
            if !read_it(&locked(&followed.0)) {
                continue;
            }
            let _ = self.tool_events.send(ToolEvent {
                tool_id: id.tool_id,
                kind: ToolEventKind::FollowedQueryOutdated {
                    followed_as: id.followed_as.clone(),
                },
            });
        }
    }
}
