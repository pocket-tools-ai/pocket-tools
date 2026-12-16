//! The tool editor between devices, with a coding model that says what the
//! test wrote for it: what an editor's draft is and what it runs on, what
//! stopping leaves, and what being done makes of it.

use std::sync::Arc;

use serde_json::{Value, json};
use tool_editor::{
    Block,
    scripted::{Scripted, asks, says},
};

use super::{EditorMode, Editors, EditorsError, Finished, OfDraft};
use crate::tools::test_device::{
    Device, MemRelay, add_item, file_of, items, shopping_list, until, until_items,
};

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
    let model = Scripted::saying(Vec::new());
    (model.clone(), Editors::new(Some(model)))
}

impl Editors {
    /// A call as a draft makes it: a method's name and its arguments.
    async fn call(
        &self,
        editor_id: &str,
        stand_in: OfDraft,
        method: &str,
        args: &[Value],
    ) -> Result<Value, EditorsError> {
        let call = tool_store::Call::parse(method, args).map_err(EditorsError::Refused)?;
        self.answer(editor_id, stand_in, call).await
    }
}

fn draft(editors: &Editors, editor_id: &str, path: &str) -> String {
    String::from_utf8(editors.draft_file(editor_id, path).unwrap()).unwrap()
}

async fn items_topic(editors: &Editors, editor_id: &str) -> String {
    let topic = editors
        .call(
            editor_id,
            OfDraft::Shown,
            "topic",
            &[json!("items"), json!("")],
        )
        .await;
    topic.unwrap().as_str().unwrap().to_string()
}

/// Every item's text in the topic, read as a tool reads it: each log's
/// length, then all of each log.
async fn items_in(
    editors: &Editors,
    editor_id: &str,
    stand_in: OfDraft,
    topic: &str,
) -> Vec<String> {
    let logs = editors
        .call(editor_id, stand_in, "allLogsForTopic", &[json!(topic)])
        .await
        .unwrap();
    let mut texts = Vec::new();
    for log in logs.as_array().unwrap() {
        let whole_log = [
            json!(topic),
            log["logId"].clone(),
            json!(0),
            log["length"].clone(),
        ];
        let ops = editors
            .call(editor_id, stand_in, "getLog", &whole_log)
            .await
            .unwrap();
        for op in ops.as_array().unwrap() {
            texts.push(op["payload"]["text"].as_str().unwrap().to_string());
        }
    }
    texts.sort();
    texts
}

/// What the draft on show sees in its shopping list: every item's text.
async fn shown_items(editors: &Editors, editor_id: &str) -> Vec<String> {
    let topic = items_topic(editors, editor_id).await;
    items_in(editors, editor_id, OfDraft::Shown, &topic).await
}

/// Writes an item as the draft on show would.
async fn write_shown(
    editors: &Editors,
    editor_id: &str,
    payload: Value,
) -> Result<Value, EditorsError> {
    let topic = items_topic(editors, editor_id).await;
    let args = [json!(topic), json!("add-item"), payload, json!({})];
    editors
        .call(editor_id, OfDraft::Shown, "createOperation", &args)
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_reads_what_the_tool_had_and_what_each_call_added() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let (_model, editors) = editors();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;

    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);
    write_shown(&editors, &editor, json!({ "text": "llet" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editors, &editor).await, ["llet", "pomes"]);

    // What the rules refuse adds nothing.
    write_shown(&editors, &editor, json!({ "text": "" }))
        .await
        .unwrap_err();
    assert_eq!(shown_items(&editors, &editor).await, ["llet", "pomes"]);

    // Once the editor is gone, so is what could be read.
    let topic = items_topic(&editors, &editor).await;
    editors.discard(&editor);
    let topic = [json!(topic)];
    let gone = editors.call(&editor, OfDraft::Shown, "allLogsForTopic", &topic);
    gone.await.unwrap_err();
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_draft_becomes_the_tools_newest_version_when_done() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    let opened = editors.open(&marta.tools, compra).await.unwrap();
    assert_eq!(
        (opened.mode, opened.name.as_str()),
        (EditorMode::Editing, "Compra")
    );
    let editor = opened.editor_id;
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
        tool_editor::Change {
            said: "El títol ara diu Llista.".to_string(),
            changed: true,
            name: "Compra".to_string(),
        }
    );
    // The editor shows the draft; the tool itself is as it was.
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Llista</h1>");
    assert_eq!(file_of(&marta, compra, "index.html").await, "<h1>Hola</h1>");

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    assert_eq!(outcome, Some(Finished::Published));
    assert_eq!(
        file_of(&marta, compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    // Its genesis is the one it had: it is the same tool.
    assert!(
        file_of(&marta, compra, "genesis.json")
            .await
            .contains(&marta.author().to_string())
    );
    assert!(editors.draft_file(&editor, "index.html").is_none());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_draft_goes_to_the_author_saying_what_each_change_did() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    marta.tools.close(compra).await;
    // Marta's version has to reach Joan for a change to be made on it.
    let node = joan.tools.open(joans).await.unwrap();
    until("Marta's version reaches Joan", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    joan.tools.close(joans).await;
    let (model, editors) = editors();
    let opened = editors.open(&joan.tools, joans).await.unwrap();
    assert_eq!(opened.mode, EditorMode::Suggesting);
    let editor = opened.editor_id;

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

    // It waits for Marta, even though it only changes the look.
    assert_eq!(outcome, Some(Finished::Requested));
    assert_eq!(file_of(&joan, joans, "index.html").await, "<h1>Hola</h1>");
    marta.tools.open(compra).await.unwrap();
    let asked = until("the change request reaches the author", async || {
        let requests = marta.tools.tool_change_requests(compra).await.unwrap();
        let waiting = requests.waiting;
        waiting
            .into_iter()
            .find(|request| request.touches.is_some())
    })
    .await;
    assert_eq!(
        asked.touches.as_deref(),
        Some(&["index.html".to_string(), "style.css".to_string()][..])
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_change_leaves_the_draft_as_it_was() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    let editors = Arc::new(editors);
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;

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
        (model.sent().len() == 2).then_some(())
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
    assert_eq!(file_of(&marta, compra, "index.html").await, "<h1>Hola</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_discarded_draft_is_gone() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let (model, editors) = editors();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    model.then(retitled("El títol ara diu Llista."));
    editors
        .request_change(&editor, "un títol més clar")
        .await
        .unwrap();

    editors.discard(&editor);

    assert!(editors.draft_file(&editor, "index.html").is_none());
    assert!(matches!(
        editors.draft(&editor),
        Err(EditorsError::NotEditing)
    ));
    let gone = editors.finish(&marta.tools, &editor).await;
    assert!(matches!(gone, Err(EditorsError::NotEditing)));
    assert_eq!(file_of(&marta, compra, "index.html").await, "<h1>Hola</h1>");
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
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let (model, editors) = editors();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;

    // The draft sees what the tool has, and writes next to it.
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);
    write_shown(&editors, &editor, json!({ "text": "a" }))
        .await
        .unwrap();
    write_shown(&editors, &editor, json!({ "text": "llet" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editors, &editor).await, ["a", "llet", "pomes"]);

    // New rules are tried by hand before anybody else has them. What was
    // written here under the old ones is gone; the copy never is.
    model.then(longer_names("Ara cal més d'una lletra."));
    editors
        .request_change(&editor, "que calgui més d'una lletra")
        .await
        .unwrap();
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);
    let refused = write_shown(&editors, &editor, json!({ "text": "b" })).await;
    assert!(matches!(refused, Err(EditorsError::Refused(_))));

    // Being done publishes the files. What was written in the editor went
    // nowhere: the tool has what it had.
    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();
    assert_eq!(outcome, Some(Finished::Published));
    marta.tools.open(compra).await.unwrap();
    let only_pomes = [(marta.author(), "pomes".to_string())];
    until_items(&marta, compra, &[(marta.author(), "pomes")]).await;
    assert_eq!(items(&marta, compra).await, only_pomes);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_is_a_tool_once_the_person_is_done() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let (model, editors) = editors();
    let opened = editors.create(&marta.tools, "  Compra ").await.unwrap();
    assert_eq!(
        (opened.mode, opened.name.as_str()),
        (EditorMode::Creating, "Compra")
    );
    let editor = opened.editor_id;
    assert!(draft(&editors, &editor, "manifest.json").contains("\"Compra\""));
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
    write_shown(&editors, &editor, json!({ "text": "pomes" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);
    assert!(marta.tools.recorded().is_empty());

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    let Some(Finished::Created { tool_id }) = outcome else {
        panic!("the draft should have become a tool: {outcome:?}");
    };
    // It is Marta's, begins with the rules it was given, and has no data.
    let genesis = file_of(&marta, tool_id, "genesis.json").await;
    assert!(genesis.contains(&marta.author().to_string()));
    let tool = marta.tools.get(tool_id).await.unwrap();
    assert_eq!(tool.manifest.name, "Compra");
    assert_eq!(tool.genesis().rules, tool.rules_hash());
    assert_eq!(tool.earlier_rules().count(), 0);
    add_item(&marta, tool_id, "llet").await;
    until_items(&marta, tool_id, &[(marta.author(), "llet")]).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_says_whether_it_changed_and_whether_anything_was_made_of_it() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let (model, editors) = editors();
    let editor = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    let opened = editors.draft(&editor).unwrap();
    assert_eq!(
        (
            opened.name.as_str(),
            opened.mode,
            opened.changed,
            opened.blank
        ),
        ("Eina nova", EditorMode::Creating, false, true)
    );

    // Named, nothing is made of it yet.
    editors.rename(&editor, "Compra").await.unwrap();
    let named = editors.draft(&editor).unwrap();
    assert_eq!(
        (named.name.as_str(), named.changed, named.blank),
        ("Compra", true, true)
    );
    assert_ne!(named.files, opened.files);

    // A question changes nothing.
    model.then(vec![says("Encara no fa res.")]);
    editors.ask(&editor, "què fa?").await.unwrap();
    assert_eq!(editors.draft(&editor).unwrap(), named);

    model.then(vec![
        asks(
            "write_file",
            json!({ "path": "index.html", "contents": "<h1>Compra</h1>" }),
        ),
        says("Fet."),
    ]);
    editors.request_change(&editor, "un títol").await.unwrap();
    let made = editors.draft(&editor).unwrap();
    assert!(made.changed && !made.blank, "{made:?}");
    assert_ne!(made.files, named.files);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_and_left_alone_never_exists() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let (_model, editors) = editors();
    assert!(editors.create(&marta.tools, " ").await.is_err());
    let editor = editors
        .create(&marta.tools, "Compra")
        .await
        .unwrap()
        .editor_id;

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    assert_eq!(outcome, None);
    assert!(marta.tools.recorded().is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_and_discarded_was_only_ever_in_its_editor() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let (_model, editors) = editors();
    let editor = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    editors.rename(&editor, "Compra").await.unwrap();

    editors.discard(&editor);

    assert!(marta.tools.recorded().is_empty());
    let passing = marta.files.passing_network_dir().unwrap();
    std::fs::remove_dir(&passing).unwrap();
    let networks = std::fs::read_dir(passing.parent().unwrap()).unwrap();
    assert_eq!(networks.count(), 0);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_is_made_with_the_name_it_was_given_last() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let (_model, editors) = editors();
    let editor = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;

    assert!(editors.rename(&editor, " ").await.is_err());
    let kept = editors.rename(&editor, " Compra ").await.unwrap();
    assert_eq!(kept, "Compra");
    assert!(draft(&editors, &editor, "manifest.json").contains("\"Compra\""));
    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();

    let Some(Finished::Created { tool_id }) = outcome else {
        panic!("the renamed draft should have become a tool: {outcome:?}");
    };
    let tool = marta.tools.get(tool_id).await.unwrap();
    assert_eq!(tool.manifest.name, "Compra");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_author_tries_a_change_request_on_the_newest_version_and_accepts_it() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(compra).await).await;
    marta.tools.close(compra).await;
    let node = joan.tools.open(joans).await.unwrap();
    until("Marta's version reaches Joan", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    joan.tools.close(joans).await;
    let (model, editors) = editors();
    let joans_editor = editors.open(&joan.tools, joans).await.unwrap().editor_id;
    model.then(retitled("El títol ara diu Llista."));
    editors
        .request_change(&joans_editor, "un títol més clar")
        .await
        .unwrap();
    editors.finish(&joan.tools, &joans_editor).await.unwrap();

    // Meanwhile Marta changes the same title her own way.
    let martas_editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    model.then(vec![
        asks(
            "edit_file",
            json!({ "path": "index.html", "old": "Hola", "new": "Mercat" }),
        ),
        says("Ara diu Mercat."),
    ]);
    editors
        .request_change(&martas_editor, "posa-hi Mercat")
        .await
        .unwrap();
    editors.finish(&marta.tools, &martas_editor).await.unwrap();

    let change_request = until("the change request reaches Marta", async || {
        marta.tools.open(compra).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        marta.tools.close(compra).await;
        let requests = marta.tools.tool_change_requests(compra).await.unwrap();
        let waiting = requests.waiting;
        waiting.into_iter().next().map(|request| request.hash)
    })
    .await;
    let opened = editors
        .open_change_request(&marta.tools, compra, change_request)
        .await
        .unwrap();
    assert_eq!(opened.mode, EditorMode::TryingRequest);
    let editor = opened.editor_id;
    // Both changed the title: until the coding agent brings Joan's over,
    // the draft keeps Marta's.
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Mercat</h1>");
    model.then(vec![
        asks(
            "edit_file",
            json!({ "path": "index.html", "old": "Mercat", "new": "Llista del Mercat" }),
        ),
        says("He ajuntat els dos títols."),
    ]);
    let resolved = editors.resolve(&editor).await.unwrap();
    assert!(resolved.left_out.is_empty());
    assert_eq!(resolved.change.unwrap().said, "He ajuntat els dos títols.");
    assert_eq!(
        draft(&editors, &editor, "index.html"),
        "<h1>Llista del Mercat</h1>"
    );
    // Only once.
    assert!(editors.resolve(&editor).await.unwrap().change.is_none());

    let outcome = editors.finish(&marta.tools, &editor).await.unwrap();
    assert_eq!(outcome, Some(Finished::Accepted));
    assert_eq!(
        file_of(&marta, compra, "index.html").await,
        "<h1>Llista del Mercat</h1>"
    );
    until("accepting closes it", async || {
        let requests = marta.tools.tool_change_requests(compra).await.unwrap();
        requests.waiting.is_empty().then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_render_runs_on_a_copy_of_what_was_written_and_keeps_what_it_writes() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let (editors, mut requests) = Editors::new(Some(Scripted::saying(Vec::new()))).rendering();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let items = [json!("items"), json!("")];
    editors
        .call(&editor, OfDraft::Rendered, "topic", &items)
        .await
        .unwrap_err();

    let files = super::locked(&editors.session(&editor).unwrap().shown)
        .files()
        .clone();
    let renderer = editors.renders.for_editor(&editor);
    let rendering = tokio::spawn(async move { renderer.render(&files).await });
    let render = requests.recv().await.unwrap();
    let topic = editors
        .call(&editor, OfDraft::Rendered, "topic", &items)
        .await
        .unwrap();
    let args = [
        topic.clone(),
        json!("add-item"),
        json!({ "text": "llet" }),
        json!({}),
    ];
    editors
        .call(&editor, OfDraft::Rendered, "createOperation", &args)
        .await
        .unwrap();
    let rendered = items_in(
        &editors,
        &editor,
        OfDraft::Rendered,
        topic.as_str().unwrap(),
    )
    .await;
    assert_eq!(rendered, ["llet", "pomes"]);
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);

    editors.render_answered(
        render.request,
        crate::renders::PageShown::NothingShowedIt("seen".to_string()),
    );
    rendering.await.unwrap().unwrap_err();
    marta.close().await;
}
