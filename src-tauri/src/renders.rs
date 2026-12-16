//! Showing a draft as the person would see it, each time the coding agent
//! checks it. The files being checked get an address of their own, apart
//! from the draft on show. The interface is asked to load them in a hidden
//! frame of a phone's size, and a probe in the page tells it what it found,
//! which the interface hands back. Whoever reaches the interface reads what
//! it is asked from a stream, and hands back its answers.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};
use tool::ToolBundle;
use tool_editor::{NotRendered, RenderReport, Renderer};

// The interface gives up on a silent page itself, at ten seconds, and tears
// it down. But a busy loop in the frame runs on the interface's own thread
// and freezes that timer too, so the check would wait until Stop: this one
// ends the check a little after the interface would have.
const BACKSTOP: Duration = Duration::from_secs(15);

/// What the interface hears when a draft is to be rendered.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "render-draft")]
pub struct RenderAsked {
    pub request: u64,
    pub editor_id: String,
}

/// What the interface answers for one render.
#[derive(Deserialize, Debug, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PageShown {
    Rendered(RenderReport),
    DidNotFinishWithin(u64),
    NothingShowedIt(String),
}

type Waiting = oneshot::Sender<Result<RenderReport, NotRendered>>;

pub struct Renders {
    /// Nobody reads these where there is no interface to render in, as in
    /// tests.
    asked: mpsc::UnboundedSender<RenderAsked>,
    /// By editor id: the request that renders them, and the files.
    being_rendered: Mutex<HashMap<String, (u64, Arc<ToolBundle>)>>,
    waiting: Mutex<HashMap<u64, Waiting>>,
    last_request: AtomicU64,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("nothing panics while holding it")
}

impl Renders {
    /// The renders, and each draft the interface is asked to render from
    /// now on: whoever reads them has it rendered, and hands back what it
    /// found, or that it could not be asked, with `answered`. Once nobody
    /// reads them, nothing is rendered.
    pub fn new() -> (Arc<Self>, mpsc::UnboundedReceiver<RenderAsked>) {
        let (asked, to_render) = mpsc::unbounded_channel();
        let renders = Renders {
            asked,
            being_rendered: Mutex::default(),
            waiting: Mutex::default(),
            last_request: AtomicU64::default(),
        };
        (Arc::new(renders), to_render)
    }

    /// A renderer for the drafts of one editor.
    pub fn for_editor(self: &Arc<Self>, editor_id: &str) -> Arc<dyn Renderer> {
        Arc::new(EditorRenderer {
            renders: self.clone(),
            editor_id: editor_id.to_string(),
        })
    }

    /// What the editor's check renders now, and the request rendering it.
    pub fn being_rendered(&self, editor_id: &str) -> Option<(u64, Arc<ToolBundle>)> {
        locked(&self.being_rendered).get(editor_id).cloned()
    }

    /// One file of what the editor's check renders now.
    pub fn file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        let files = locked(&self.being_rendered).get(editor_id)?.1.clone();
        files.files().get(path).cloned()
    }

    /// The interface's answer. One nobody waits for any more is dropped.
    pub fn answered(&self, request: u64, page: PageShown) {
        let Some(waiting) = locked(&self.waiting).remove(&request) else {
            return;
        };
        let _ = waiting.send(match page {
            PageShown::Rendered(report) => Ok(report),
            PageShown::DidNotFinishWithin(within_seconds) => {
                Err(NotRendered::DidNotFinish { within_seconds })
            }
            PageShown::NothingShowedIt(why) => Err(NotRendered::NothingShowedIt(why)),
        });
    }
}

struct EditorRenderer {
    renders: Arc<Renders>,
    editor_id: String,
}

/// Forgets a render however it ends: answered, given up on, or dropped with
/// the change it was part of.
struct Forget<'a> {
    renders: &'a Renders,
    request: u64,
    editor_id: &'a str,
}

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        locked(&self.renders.waiting).remove(&self.request);
        let mut being_rendered = locked(&self.renders.being_rendered);
        if being_rendered
            .get(self.editor_id)
            .map(|(request, _)| *request)
            == Some(self.request)
        {
            being_rendered.remove(self.editor_id);
        }
    }
}

#[async_trait::async_trait]
impl Renderer for EditorRenderer {
    async fn render(&self, files: &ToolBundle) -> Result<RenderReport, NotRendered> {
        let renders = &self.renders;
        let request = renders.last_request.fetch_add(1, Ordering::Relaxed) + 1;
        let (answer, answered) = oneshot::channel();
        locked(&renders.waiting).insert(request, answer);
        locked(&renders.being_rendered)
            .insert(self.editor_id.clone(), (request, Arc::new(files.clone())));
        let _forget = Forget {
            renders,
            request,
            editor_id: &self.editor_id,
        };
        let asked = RenderAsked {
            request,
            editor_id: self.editor_id.clone(),
        };
        if renders.asked.send(asked).is_err() {
            return Err(NotRendered::NothingShowedIt(
                "nothing here can show a tool".to_string(),
            ));
        }
        match tokio::time::timeout(BACKSTOP, answered).await {
            Ok(Ok(page)) => page,
            Ok(Err(_)) => Err(NotRendered::NothingShowedIt(
                "the render was dropped".to_string(),
            )),
            Err(_) => Err(NotRendered::DidNotFinish {
                within_seconds: BACKSTOP.as_secs(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use tool_editor::PageFinding;

    use super::*;

    fn page(text: &str) -> ToolBundle {
        let files = BTreeMap::from([("index.html".to_string(), text.as_bytes().to_vec())]);
        ToolBundle::new(files).unwrap()
    }

    #[tokio::test]
    async fn the_files_are_shown_while_the_interface_renders_them() {
        let (renders, mut requests) = Renders::new();
        let renderer = renders.for_editor("e1");
        let files = page("<h1>Hola</h1>");

        let rendering = tokio::spawn(async move { renderer.render(&files).await });
        let asked = requests.recv().await.unwrap();
        assert_eq!(asked.editor_id, "e1");
        assert_eq!(renders.file("e1", "index.html").unwrap(), b"<h1>Hola</h1>");
        let found = RenderReport {
            errors: vec![PageFinding {
                kind: "console-error".to_string(),
                ..PageFinding::default()
            }],
            ..RenderReport::default()
        };
        renders.answered(asked.request, PageShown::Rendered(found.clone()));

        assert_eq!(rendering.await.unwrap(), Ok(found));
        // Once answered, the address shows nothing.
        assert_eq!(renders.file("e1", "index.html"), None);
    }

    #[tokio::test]
    async fn a_page_the_interface_could_not_show_says_why() {
        let (renders, mut requests) = Renders::new();
        let renderer = renders.for_editor("e1");

        let rendering = tokio::spawn(async move { renderer.render(&page("")).await });
        let asked = requests.recv().await.unwrap();
        renders.answered(
            asked.request,
            PageShown::NothingShowedIt("no frame".to_string()),
        );

        assert_eq!(
            rendering.await.unwrap(),
            Err(NotRendered::NothingShowedIt("no frame".to_string()))
        );
    }

    #[tokio::test]
    async fn a_render_dropped_midway_leaves_nothing() {
        let (renders, mut requests) = Renders::new();
        let renderer = renders.for_editor("e1");

        let rendering = tokio::spawn(async move { renderer.render(&page("x")).await });
        let asked = requests.recv().await.unwrap();
        rendering.abort();
        let _ = rendering.await;

        assert_eq!(renders.file("e1", "index.html"), None);
        assert!(locked(&renders.waiting).is_empty());
        // A late answer goes nowhere.
        renders.answered(
            asked.request,
            PageShown::NothingShowedIt("late".to_string()),
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_never_answered_for_does_not_finish() {
        let (renders, mut requests) = Renders::new();
        let renderer = renders.for_editor("e1");

        let rendering = tokio::spawn(async move { renderer.render(&page("x")).await });
        let asked = requests.recv().await.unwrap();

        assert_eq!(
            rendering.await.unwrap(),
            Err(NotRendered::DidNotFinish { within_seconds: 15 })
        );
        assert_eq!(renders.file("e1", "index.html"), None);
        assert!(locked(&renders.waiting).is_empty());
        // The interface, unfrozen at last, answers for nothing.
        renders.answered(asked.request, PageShown::DidNotFinishWithin(10));
    }

    #[tokio::test]
    async fn without_an_interface_nothing_is_rendered() {
        let (renders, nobody_reads) = Renders::new();
        drop(nobody_reads);
        let renderer = renders.for_editor("e1");

        let rendered = renderer.render(&page("x")).await;

        assert!(rendered.is_err());
    }

    #[test]
    fn the_interface_answers_in_camel_case() {
        let shown: PageShown = serde_json::from_value(serde_json::json!({
            "rendered": {
                "errors": [{ "kind": "unhandled-rejection", "at": "app.js:4", "message": "nope" }],
                "layout": [],
                "outline": ["h1 0,0 390×44 \"Hola\""],
            }
        }))
        .unwrap();
        let PageShown::Rendered(report) = shown else {
            panic!("it was rendered");
        };
        assert_eq!(report.errors[0].at, "app.js:4");
        let unfinished: PageShown =
            serde_json::from_value(serde_json::json!({ "didNotFinishWithin": 10 })).unwrap();
        assert!(matches!(unfinished, PageShown::DidNotFinishWithin(10)));
        let unshown: PageShown =
            serde_json::from_value(serde_json::json!({ "nothingShowedIt": "no" })).unwrap();
        assert!(matches!(unshown, PageShown::NothingShowedIt(why) if why == "no"));
    }
}
