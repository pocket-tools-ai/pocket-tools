//! Requests that only a window can answer: each goes to it as an event with a
//! number, and it answers with a command and the same number.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

use tauri::{AppHandle, EventTarget};
use tauri_specta::Event;
use tokio::sync::oneshot;

pub struct WindowRequests<A> {
    waiting: Mutex<WaitingAnswers<A>>,
}

struct WaitingAnswers<A> {
    last_asked: u32,
    by_asked: HashMap<u32, WaitingAnswer<A>>,
}

struct WaitingAnswer<A> {
    window: String,
    answer: oneshot::Sender<A>,
}

impl<A> Default for WindowRequests<A> {
    fn default() -> Self {
        WindowRequests {
            waiting: Mutex::new(WaitingAnswers {
                last_asked: 0,
                by_asked: HashMap::new(),
            }),
        }
    }
}

impl<A> WindowRequests<A> {
    /// What `window` answers to the event that `question` makes with its
    /// number, or nothing if it closes first.
    pub async fn ask<E: Event + serde::Serialize + Clone>(
        &self,
        app: &AppHandle,
        window: &str,
        question: impl FnOnce(u32) -> E,
    ) -> Option<A> {
        let (answer, answered) = oneshot::channel();
        let asked = self.wait_for(window, answer);
        let _forgotten_once_done = Forget {
            asking: self,
            asked,
        };
        let to_window = EventTarget::webview_window(window);
        question(asked).emit_to(app, to_window).ok()?;
        answered.await.ok()
    }

    pub fn answer(&self, asked: u32, answer: A) {
        let waiting = self.waiting().by_asked.remove(&asked);
        if let Some(waiting) = waiting {
            let _ = waiting.answer.send(answer);
        }
    }

    pub fn window_closed(&self, window: &str) {
        self.waiting()
            .by_asked
            .retain(|_, waiting| waiting.window != window);
    }

    fn wait_for(&self, window: &str, answer: oneshot::Sender<A>) -> u32 {
        let mut waiting = self.waiting();
        waiting.last_asked = waiting.last_asked.wrapping_add(1);
        let asked = waiting.last_asked;
        let window = window.to_string();
        waiting
            .by_asked
            .insert(asked, WaitingAnswer { window, answer });
        asked
    }

    fn waiting(&self) -> MutexGuard<'_, WaitingAnswers<A>> {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Whoever asks may stop waiting before there is an answer.
struct Forget<'a, A> {
    asking: &'a WindowRequests<A>,
    asked: u32,
}

impl<A> Drop for Forget<'_, A> {
    fn drop(&mut self) {
        self.asking.waiting().by_asked.remove(&self.asked);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn each_question_gets_its_own_answer() {
        let asking = WindowRequests::default();
        let (one, one_answered) = oneshot::channel();
        let (other, other_answered) = oneshot::channel();
        let one = asking.wait_for("main", one);
        let other = asking.wait_for("main", other);
        asking.answer(other, "other");
        asking.answer(one, "one");
        assert_eq!(one_answered.await, Ok("one"));
        assert_eq!(other_answered.await, Ok("other"));
    }

    #[tokio::test]
    async fn a_window_that_closes_answers_nothing() {
        let asking = WindowRequests::<bool>::default();
        let (closes, closed) = oneshot::channel();
        let (stays, stayed) = oneshot::channel();
        asking.wait_for("a tool", closes);
        let asked = asking.wait_for("main", stays);
        asking.window_closed("a tool");
        assert!(closed.await.is_err());
        asking.answer(asked, true);
        assert_eq!(stayed.await, Ok(true));
    }
}
