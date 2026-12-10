//! The tool editor between devices, with a coding model that says what the
//! test wrote for it: what a session's draft is, what stopping leaves, and
//! what being done makes of it.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use serde_json::{Value, json};
use tool_editor::{Block, Model, ModelError, Request};

use super::{ChangeTold, Editors, EditorsError};
use crate::tools::{
    EditOutcome,
    test_device::{Device, file_of, mailbox, shopping_list, until},
};

/// Says one message per call, and never answers once it has none left.
#[derive(Default)]
struct Scripted {
    script: Mutex<VecDeque<Vec<Block>>>,
    calls: Mutex<usize>,
}

impl Scripted {
    fn then(&self, more: Vec<Vec<Block>>) {
        self.script.lock().unwrap().extend(more);
    }
}

#[async_trait::async_trait]
impl Model for Scripted {
    async fn respond(&self, _request: Request<'_>) -> Result<Vec<Block>, ModelError> {
        *self.calls.lock().unwrap() += 1;
        let next = self.script.lock().unwrap().pop_front();
        match next {
            Some(blocks) => Ok(blocks),
            None => std::future::pending().await,
        }
    }
}

fn asks(name: &str, input: Value) -> Vec<Block> {
    vec![Block::ToolUse {
        id: format!("call-{name}"),
        name: name.to_string(),
        input,
    }]
}

fn says(text: &str) -> Vec<Block> {
    vec![Block::Text(text.to_string())]
}

/// What a coding model does after "make the title say Llista".
fn retitled(said: &str) -> Vec<Vec<Block>> {
    vec![
        asks(
            "edit_file",
            json!({ "path": "index.html", "old": "Hola", "new": "Llista" }),
        ),
        asks("check", json!({})),
        says(said),
    ]
}

fn editors() -> (Arc<Scripted>, Editors) {
    let model = Arc::new(Scripted::default());
    (model.clone(), Editors::with_model(model))
}

fn draft(editors: &Editors, tool_id: &str, path: &str) -> String {
    String::from_utf8(editors.draft_file(tool_id, path).unwrap()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_draft_becomes_the_tools_newest_version_when_done() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    editors.open(&marta.tools, &compra).await.unwrap();
    assert_eq!(draft(&editors, &compra, "index.html"), "<h1>Hola</h1>");
    // What the app keeps is not part of a draft.
    assert!(editors.draft_file(&compra, "origin.json").is_none());

    model.then(retitled("El títol ara diu Llista."));
    let told = editors
        .request_change(&compra, "que el títol digui Llista")
        .await
        .unwrap();

    assert_eq!(
        told,
        ChangeTold {
            said: "El títol ara diu Llista.".to_string(),
            changed: true,
        }
    );
    // The editor shows the draft; the tool itself is as it was.
    assert_eq!(draft(&editors, &compra, "index.html"), "<h1>Llista</h1>");
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );

    let outcome = editors.finish(&marta.tools, &compra).await.unwrap();

    assert!(matches!(outcome, Some(EditOutcome::Published { .. })));
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    // Its origin is the one it had: it is the same tool.
    assert!(
        file_of(&marta, &compra, "origin.json")
            .await
            .contains(&marta.author())
    );
    assert!(editors.draft_file(&compra, "index.html").is_none());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_draft_goes_to_the_author_saying_what_each_change_did() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    marta.tools.close(&compra).await;
    let (model, editors) = editors();
    editors.open(&joan.tools, &joans).await.unwrap();

    model.then(retitled("El títol ara diu Llista."));
    editors
        .request_change(&joans, "un títol més clar")
        .await
        .unwrap();
    model.then(vec![
        asks(
            "write_file",
            json!({ "path": "style.css", "contents": "h1 { color: green }" }),
        ),
        says("I és verd."),
    ]);
    editors.request_change(&joans, "i verd").await.unwrap();
    let outcome = editors.finish(&joan.tools, &joans).await.unwrap();

    // A change of the look runs for Joan already.
    let Some(EditOutcome::Requested {
        change_request,
        applied: true,
    }) = outcome
    else {
        panic!("the draft should have gone to the author: {outcome:?}");
    };
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    marta.tools.open(&compra).await.unwrap();
    let asked = until("the change request reaches the author", async || {
        let requests = marta.tools.change_requests(&compra).await.unwrap();
        requests
            .into_iter()
            .find(|request| request.hash == change_request)
    })
    .await;
    assert_eq!(asked.summary, "El títol ara diu Llista. I és verd.");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_change_leaves_the_draft_as_it_was() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    let editors = Arc::new(editors);
    editors.open(&marta.tools, &compra).await.unwrap();

    // The model edits and then takes forever.
    model.then(vec![asks(
        "edit_file",
        json!({ "path": "index.html", "old": "Hola", "new": "Llista" }),
    )]);
    let running = tokio::spawn({
        let (editors, compra) = (editors.clone(), compra.clone());
        async move { editors.request_change(&compra, "un títol més clar").await }
    });
    until("the change is under way", async || {
        (*model.calls.lock().unwrap() == 2).then_some(())
    })
    .await;

    // One request at a time: nothing queues behind it.
    let second = editors.ask(&compra, "què diu el títol?").await;
    assert!(matches!(second, Err(EditorsError::Busy)));

    editors.stop(&compra);

    assert!(matches!(running.await.unwrap(), Err(EditorsError::Stopped)));
    assert_eq!(draft(&editors, &compra, "index.html"), "<h1>Hola</h1>");

    // The next request works on the tool as it was, and being done with
    // nothing changed changes nothing.
    model.then(vec![says("Diu Hola.")]);
    assert_eq!(
        editors.ask(&compra, "què diu el títol?").await.unwrap(),
        "Diu Hola."
    );
    let outcome = editors.finish(&marta.tools, &compra).await.unwrap();
    assert_eq!(outcome, None);
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_discarded_draft_is_gone() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    editors.open(&marta.tools, &compra).await.unwrap();
    model.then(retitled("El títol ara diu Llista."));
    editors
        .request_change(&compra, "un títol més clar")
        .await
        .unwrap();

    editors.discard(&compra);

    assert!(editors.draft_file(&compra, "index.html").is_none());
    let gone = editors.finish(&marta.tools, &compra).await;
    assert!(matches!(gone, Err(EditorsError::NotEditing)));
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );
    marta.close().await;
}
