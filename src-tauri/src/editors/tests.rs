//! The tool editor between devices, with a coding model that says what the
//! test wrote for it: what an editor's draft is and what it runs on, what
//! stopping leaves, and what being done makes of it.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use serde_json::{Value, json};
use tool_editor::{Block, Model, ModelError, Request};

use super::{ChangeTold, Editors, EditorsError, Finished};
use crate::tools::test_device::{
    Device, add_item, file_of, items, mailbox, shopping_list, until, until_items,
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
    (
        model.clone(),
        Editors::new(Some(model), Arc::new(|_, _| {})),
    )
}

fn draft(editors: &Editors, editor_id: &str, path: &str) -> String {
    String::from_utf8(editors.draft_file(editor_id, path).unwrap()).unwrap()
}

/// What the draft on show sees in its shopping list: every item's text.
fn shown_items(editors: &Editors, editor_id: &str) -> Vec<String> {
    let topic = editors.call(editor_id, "topic", &[json!("items")]).unwrap();
    let logs = editors.logs(editor_id, topic.as_str().unwrap()).unwrap();
    let mut texts: Vec<String> = logs
        .iter()
        .flat_map(|log| &log.ops)
        .map(|op| op.payload["text"].as_str().unwrap().to_string())
        .collect();
    texts.sort();
    texts
}

/// Writes an item as the draft on show would.
fn write_shown(editors: &Editors, editor_id: &str, payload: Value) -> Result<Value, EditorsError> {
    let topic = editors.call(editor_id, "topic", &[json!("items")]).unwrap();
    editors.call(
        editor_id,
        "createOperation",
        &[topic, json!("add-item"), payload],
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_draft_becomes_the_tools_newest_version_when_done() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    let editor = editors.open(&marta.tools, &compra).await.unwrap();
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Hola</h1>");
    // What the app keeps is not part of a draft.
    assert!(editors.draft_file(&editor, "genesis.json").is_none());

    model.then(retitled("El títol ara diu Llista."));
    let told = editors
        .request_change(&editor, "que el títol digui Llista")
        .await
        .unwrap();

    assert_eq!(
        told,
        ChangeTold {
            said: "El títol ara diu Llista.".to_string(),
            changed: true,
            dropped: 0,
        }
    );
    // The editor shows the draft; the tool itself is as it was.
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Llista</h1>");
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    assert_eq!(outcome, Some(Finished::Published));
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    // Its genesis is the one it had: it is the same tool.
    assert!(
        file_of(&marta, &compra, "genesis.json")
            .await
            .contains(&marta.author())
    );
    assert!(editors.draft_file(&editor, "index.html").is_none());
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
    let editor = editors.open(&joan.tools, &joans).await.unwrap();

    model.then(retitled("El títol ara diu Llista."));
    editors
        .request_change(&editor, "un títol més clar")
        .await
        .unwrap();
    model.then(vec![
        asks(
            "write_file",
            json!({ "path": "style.css", "contents": "h1 { color: green }" }),
        ),
        says("I és verd."),
    ]);
    editors.request_change(&editor, "i verd").await.unwrap();
    let outcome = editors.finish(&joan.tools, &editor).await.unwrap();

    // A change of the look runs for Joan already.
    assert_eq!(outcome, Some(Finished::Requested { applied: true }));
    assert_eq!(
        file_of(&joan, &joans, "index.html").await,
        "<h1>Llista</h1>"
    );
    marta.tools.open(&compra).await.unwrap();
    let asked = until("the change request reaches the author", async || {
        let requests = marta.tools.change_requests(&compra).await.unwrap();
        requests.into_iter().next()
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
    let editor = editors.open(&marta.tools, &compra).await.unwrap();

    // The model edits and then takes forever.
    model.then(vec![asks(
        "edit_file",
        json!({ "path": "index.html", "old": "Hola", "new": "Llista" }),
    )]);
    let running = tokio::spawn({
        let (editors, editor) = (editors.clone(), editor.clone());
        async move { editors.request_change(&editor, "un títol més clar").await }
    });
    until("the change is under way", async || {
        (*model.calls.lock().unwrap() == 2).then_some(())
    })
    .await;

    // One request at a time: nothing queues behind it.
    let second = editors.ask(&editor, "què diu el títol?").await;
    assert!(matches!(second, Err(EditorsError::Busy)));

    editors.stop(&editor);

    assert!(matches!(running.await.unwrap(), Err(EditorsError::Stopped)));
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Hola</h1>");

    // The next request works on the tool as it was, and being done with
    // nothing changed changes nothing.
    model.then(vec![says("Diu Hola.")]);
    assert_eq!(
        editors.ask(&editor, "què diu el títol?").await.unwrap(),
        "Diu Hola."
    );
    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();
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
    let editor = editors.open(&marta.tools, &compra).await.unwrap();
    model.then(retitled("El títol ara diu Llista."));
    editors
        .request_change(&editor, "un títol més clar")
        .await
        .unwrap();

    editors.discard(&editor);

    assert!(editors.draft_file(&editor, "index.html").is_none());
    let gone = editors.finish(&marta.tools, &editor).await;
    assert!(matches!(gone, Err(EditorsError::NotEditing)));
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Hola</h1>"
    );
    marta.close().await;
}

/// What a coding model does after "items need more than one letter".
fn longer_names(said: &str) -> Vec<Vec<Block>> {
    vec![
        asks(
            "write_file",
            json!({
                "path": "topics/items/ops/add-item/validate.js",
                "contents": "export function validate(op) { return op.payload.text.trim().length > 1; }",
            }),
        ),
        asks("check", json!({})),
        says(said),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_runs_on_a_copy_of_the_tools_data_that_nothing_leaves() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, &compra, "pomes").await;
    marta.tools.close(&compra).await;
    let (model, editors) = editors();
    let editor = editors.open(&marta.tools, &compra).await.unwrap();

    // The draft sees what the tool has, and writes next to it.
    assert_eq!(shown_items(&editors, &editor), ["pomes"]);
    write_shown(&editors, &editor, json!({ "text": "a" })).unwrap();
    write_shown(&editors, &editor, json!({ "text": "llet" })).unwrap();
    assert_eq!(shown_items(&editors, &editor), ["a", "llet", "pomes"]);

    // New rules are tried by hand before anybody else has them. What was
    // written here and no longer fits is gone; the copy never is.
    model.then(longer_names("Ara cal més d'una lletra."));
    let told = editors
        .request_change(&editor, "que calgui més d'una lletra")
        .await
        .unwrap();
    assert_eq!(told.dropped, 1);
    assert_eq!(shown_items(&editors, &editor), ["llet", "pomes"]);
    let refused = write_shown(&editors, &editor, json!({ "text": "b" }));
    assert!(matches!(refused, Err(EditorsError::Refused(_))));

    // Being done publishes the files. What was written in the editor went
    // nowhere: the tool has what it had.
    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();
    assert_eq!(outcome, Some(Finished::Published));
    marta.tools.open(&compra).await.unwrap();
    let only_pomes = [(marta.author(), "pomes".to_string())];
    until_items(&marta, &compra, &[(&marta.author(), "pomes")]).await;
    assert_eq!(items(&marta, &compra).await, only_pomes);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_is_a_tool_once_the_person_is_done() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let (model, editors) = editors();
    let editor = editors.create(&marta.tools, "  Compra ").await.unwrap();
    assert!(draft(&editors, &editor, "index.html").contains("<header>Compra</header>"));
    assert!(marta.tools.recorded().is_empty());

    // The first request gives it rules, which the draft runs on at once.
    let rule = |path: &str, contents: &str| {
        asks(
            "write_file",
            json!({ "path": format!("topics/items/{path}"), "contents": contents }),
        )
    };
    model.then(vec![
        rule("topic.json", r#"{ "private": false }"#),
        rule(
            "ops/add-item/schema.json",
            r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
        ),
        rule(
            "ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.length > 0; }",
        ),
        says("Ja hi pots apuntar coses."),
    ]);
    editors
        .request_change(&editor, "una llista de la compra")
        .await
        .unwrap();
    write_shown(&editors, &editor, json!({ "text": "pomes" })).unwrap();
    assert_eq!(shown_items(&editors, &editor), ["pomes"]);
    assert!(marta.tools.recorded().is_empty());

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    let Some(Finished::Created { tool_id }) = outcome else {
        panic!("the draft should have become a tool: {outcome:?}");
    };
    // It is Marta's, begins with the rules it was given, and has no data.
    let genesis = file_of(&marta, &tool_id, "genesis.json").await;
    assert!(genesis.contains(&marta.author()));
    let tool = marta.tools.get(&tool_id).await.unwrap();
    assert_eq!(tool.manifest.name, "Compra");
    assert_eq!(tool.earlier_rules().count(), 0);
    add_item(&marta, &tool_id, "llet").await;
    until_items(&marta, &tool_id, &[(&marta.author(), "llet")]).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_and_left_alone_never_exists() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let (_model, editors) = editors();
    assert!(editors.create(&marta.tools, " ").await.is_err());
    let editor = editors.create(&marta.tools, "Compra").await.unwrap();

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    assert_eq!(outcome, None);
    assert!(marta.tools.recorded().is_empty());
    marta.close().await;
}
