//! Questions the app asked the interface that have no answer yet: each goes
//! to it as an event with an id, and it answers with a command and the same
//! id.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

use tauri::{AppHandle, EventTarget};
use tauri_specta::Event;
use tokio::sync::oneshot;

pub struct PendingQuestions<A>(Mutex<Pending<A>>);

struct Pending<A> {
    last_id: u32,
    by_id: HashMap<u32, PendingQuestion<A>>,
}

struct PendingQuestion<A> {
    /// The label of the window it was asked at.
    window: String,
    answer_sender: oneshot::Sender<A>,
}

impl<A> Default for PendingQuestions<A> {
    fn default() -> Self {
        PendingQuestions(Mutex::new(Pending {
            last_id: 0,
            by_id: HashMap::new(),
        }))
    }
}

impl<A> PendingQuestions<A> {
    /// What `window` answers to the event that `question` makes with its
    /// id, or nothing if it closes first.
    pub async fn ask<E: Event + serde::Serialize + Clone>(
        &self,
        app: &AppHandle,
        window: &str,
        question: impl FnOnce(u32) -> E,
    ) -> Option<A> {
        let (answer_sender, answer) = oneshot::channel();
        let question_id = self.add(window, answer_sender);
        let _forgotten_once_done = ForgetOnDrop {
            questions: self,
            question_id,
        };
        let to_window = EventTarget::webview_window(window);
        question(question_id).emit_to(app, to_window).ok()?;
        answer.await.ok()
    }

    pub fn answer(&self, question_id: u32, answer: A) {
        let question = self.pending().by_id.remove(&question_id);
        if let Some(question) = question {
            let _ = question.answer_sender.send(answer);
        }
    }

    pub fn window_closed(&self, window: &str) {
        self.pending()
            .by_id
            .retain(|_, question| question.window != window);
    }

    fn add(&self, window: &str, answer_sender: oneshot::Sender<A>) -> u32 {
        let mut pending = self.pending();
        pending.last_id = pending.last_id.wrapping_add(1);
        let question_id = pending.last_id;
        let window = window.to_string();
        pending.by_id.insert(
            question_id,
            PendingQuestion {
                window,
                answer_sender,
            },
        );
        question_id
    }

    fn pending(&self) -> MutexGuard<'_, Pending<A>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Whoever asks may stop waiting before there is an answer.
struct ForgetOnDrop<'a, A> {
    questions: &'a PendingQuestions<A>,
    question_id: u32,
}

impl<A> Drop for ForgetOnDrop<'_, A> {
    fn drop(&mut self) {
        self.questions.pending().by_id.remove(&self.question_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn each_question_gets_its_own_answer() {
        let questions = PendingQuestions::default();
        let (one, one_answered) = oneshot::channel();
        let (other, other_answered) = oneshot::channel();
        let one = questions.add("main", one);
        let other = questions.add("main", other);
        questions.answer(other, "other");
        questions.answer(one, "one");
        assert_eq!(one_answered.await, Ok("one"));
        assert_eq!(other_answered.await, Ok("other"));
    }

    #[tokio::test]
    async fn a_window_that_closes_answers_nothing() {
        let questions = PendingQuestions::<bool>::default();
        let (closes, closed) = oneshot::channel();
        let (stays, stayed) = oneshot::channel();
        questions.add("a tool", closes);
        let question_id = questions.add("main", stays);
        questions.window_closed("a tool");
        assert!(closed.await.is_err());
        questions.answer(question_id, true);
        assert_eq!(stayed.await, Ok(true));
    }
}
