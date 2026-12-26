//! The tool editor between devices, with the coding agent's attempts made
//! by the test as a model would ask for them: what an editor's draft is and
//! what it runs on, what dropping an attempt leaves, and what being done
//! makes of it.

use std::sync::Arc;

use serde_json::{Value, json};
use tool::{
    HISTORY_DIR, ToolId,
    api::ApiCall,
    testing::{TestTool, definition},
};
use tool_editor::{Attempt, AttemptError, RenderOutcome, RenderReport};

use super::{
    AgentRequest, ChangedToolInfo, CommitOutcome, DraftBackend, EditorMode, Editors, EditorsError,
};
use tools_runtime::ToolsRuntime;
use tools_runtime::testing::{
    Device, MemRelay, add_item, page_of, read_items, shopping_list, until, until_items,
};

impl Editors {
    /// A call as a draft makes it: a method's name and its arguments.
    async fn call(
        &self,
        editor_id: &str,
        draft_backend: DraftBackend,
        method: &str,
        args: &[Value],
    ) -> Result<Value, EditorsError> {
        let call = ApiCall::parse(method, args).map_err(EditorsError::Refused)?;
        Ok(self.answer(editor_id, draft_backend, call).await?.value)
    }

    /// A change the coding agent makes with `work`, checked and finished
    /// as the interface's loop does once the model is done.
    async fn change(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
        work: impl AsyncFnOnce(&mut Attempt) -> Result<(), AttemptError>,
    ) -> CommitOutcome {
        let request = "a change".to_string();
        let begun = self
            .begin_attempt(tools, editor_id, AgentRequest::Change { request })
            .await
            .unwrap();
        assert!(begun.opening.starts_with("Change request: a change"));
        self.work_on_attempt(editor_id, work).await.unwrap();
        let failing = self.work_on_attempt(editor_id, async |attempt| {
            attempt.failing_check(nothing_wrong()).await
        });
        assert_eq!(failing.await.unwrap(), None);
        self.commit(editor_id).await.unwrap()
    }
}

fn nothing_wrong() -> RenderOutcome {
    RenderOutcome::Rendered(RenderReport::default())
}

async fn retitle(attempt: &mut Attempt) -> Result<(), AttemptError> {
    attempt.edit_file(None, "ui/index.html", "Hola", "Llista")
}

/// One of the draft's page's files, by its path there.
fn draft(editors: &Editors, editor_id: &str, path: &str) -> String {
    String::from_utf8(editors.draft_file(editor_id, path).unwrap()).unwrap()
}

async fn items_topic(editors: &Editors, editor_id: &str) -> String {
    let topic = editors
        .call(
            editor_id,
            DraftBackend::Shown,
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
    draft_backend: DraftBackend,
    topic: &str,
) -> Vec<String> {
    let logs = editors
        .call(editor_id, draft_backend, "allLogsForTopic", &[json!(topic)])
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
            .call(editor_id, draft_backend, "getLog", &whole_log)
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
    items_in(editors, editor_id, DraftBackend::Shown, &topic).await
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
        .call(editor_id, DraftBackend::Shown, "createOperation", &args)
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_reads_what_the_tool_had_and_what_each_call_added() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let editors = Editors::default();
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
    let gone = editors.call(&editor, DraftBackend::Shown, "allLogsForTopic", &topic);
    gone.await.unwrap_err();
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_draft_becomes_the_tools_newest_version_when_done() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let opened = editors.open(&marta.tools, compra).await.unwrap();
    assert_eq!(
        (
            opened.mode,
            editors.draft(&opened.editor_id).unwrap().name.as_str()
        ),
        (EditorMode::Editing, "Compra")
    );
    let editor = opened.editor_id;
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Hola</h1>");
    // What the app keeps is not part of a draft.
    assert!(editors.draft_file(&editor, "genesis.json").is_none());

    let committed = editors.change(&marta.tools, &editor, retitle).await;

    assert!(committed.changed);
    // The editor shows the draft; the tool itself is as it was.
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Llista</h1>");
    assert_eq!(page_of(&marta, compra).await, "<h1>Hola</h1>");

    editors
        .publish_new_version(&marta.tools, &editor)
        .await
        .unwrap();
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    // Its genesis is the one it had: it is the same tool.
    let tool = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(tool.genesis().author, marta.author());
    assert!(editors.draft_file(&editor, "index.html").is_none());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_draft_goes_to_the_author_saying_what_each_change_did() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    marta.tools.close(compra).await;
    // Marta's version has to reach Joan for a change to be made on it.
    let node = joan.tools.open(joans).await.unwrap();
    until("Marta's version reaches Joan", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    joan.tools.close(joans).await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, joans).await.unwrap();
    assert_eq!(opened.mode, EditorMode::Suggesting);
    let editor = opened.editor_id;

    editors.change(&marta.tools, &editor, retitle).await;
    editors
        .change(&marta.tools, &editor, async |attempt| {
            attempt.write_file(None, "ui/style.css", "h1 { color: green }")
        })
        .await;
    let not_the_author = editors.publish_new_version(&joan.tools, &editor).await;
    assert!(matches!(not_the_author, Err(EditorsError::Refused(_))));
    editors
        .create_change_request(&joan.tools, &editor)
        .await
        .unwrap();

    // It waits for Marta, even though it only changes the look.
    assert_eq!(page_of(&joan, joans).await, "<h1>Hola</h1>");
    marta.tools.open(compra).await.unwrap();
    let asked = until("the change request reaches the author", async || {
        let waiting = marta.tools.change_requests_to_answer(compra).await.unwrap();
        waiting
            .into_iter()
            .find(|request| request.changed_files.is_some())
    })
    .await;
    assert_eq!(
        asked.changed_files.as_deref(),
        Some(&["ui/index.html".to_string(), "ui/style.css".to_string()][..])
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_attempt_leaves_the_draft_as_it_was_and_stops_what_works_on_it() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Arc::new(Editors::default());
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let request = "un títol més clar".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    editors.work_on_attempt(&editor, retitle).await.unwrap();
    let working = tokio::spawn({
        let (editors, editor) = (editors.clone(), editor.clone());
        async move {
            let never_done = async |_: &mut Attempt| std::future::pending().await;
            editors.work_on_attempt::<()>(&editor, never_done).await
        }
    });
    until("the work is under way", async || {
        let running_attempt = editors.session(&editor).unwrap().running_attempt().unwrap();
        running_attempt.attempt.try_lock().is_err().then_some(())
    })
    .await;
    let from_outside = std::future::pending::<()>();
    let waiting = editors.wait_for_attempt(&editor, from_outside);

    let (waited, ()) = tokio::join!(waiting, async { editors.drop_attempt(&editor) });

    assert!(matches!(waited, Err(EditorsError::Stopped)));
    assert!(matches!(working.await.unwrap(), Err(EditorsError::Stopped)));
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Hola</h1>");
    let gone = editors.work_on_attempt(&editor, async |attempt| attempt.list_files(None));
    assert!(matches!(gone.await, Err(EditorsError::NoAttempt)));
    assert!(matches!(
        editors.commit(&editor).await,
        Err(EditorsError::NoAttempt)
    ));

    // The next request works on the tool as it was, and being done with
    // nothing changed changes nothing.
    let question = "què diu el títol?".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Question { question })
        .await
        .unwrap();
    let read = editors.work_on_attempt(&editor, async |attempt| {
        attempt.read_file(None, "ui/index.html")
    });
    assert_eq!(read.await.unwrap(), "<h1>Hola</h1>");
    assert!(!editors.commit(&editor).await.unwrap().changed);
    let nothing_changed = editors.publish_new_version(&marta.tools, &editor).await;
    assert!(matches!(nothing_changed, Err(EditorsError::Refused(_))));
    assert_eq!(page_of(&marta, compra).await, "<h1>Hola</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_begun_takes_the_place_of_one_that_did_not_finish() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let request = "un títol més clar".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    editors.work_on_attempt(&editor, retitle).await.unwrap();

    let question = "què diu el títol?".to_string();
    let begun = editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Question { question })
        .await;

    assert!(
        begun
            .unwrap()
            .opening
            .starts_with("Question: què diu el títol?")
    );
    let read = editors.work_on_attempt(&editor, async |attempt| {
        attempt.read_file(None, "ui/index.html")
    });
    assert_eq!(read.await.unwrap(), "<h1>Hola</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_renamed_while_a_change_runs_keeps_its_name() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let request = "un títol més clar".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    editors.work_on_attempt(&editor, retitle).await.unwrap();

    assert_eq!(editors.rename(&editor, "Mercat").await.unwrap(), "Mercat");
    assert_eq!(editors.draft(&editor).unwrap().name, "Mercat");
    editors.commit(&editor).await.unwrap();

    let shown = editors.draft(&editor).unwrap();
    assert_eq!(shown.name, "Mercat");
    assert_eq!(draft(&editors, &editor, "index.html"), "<h1>Llista</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_discarded_draft_is_gone() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    editors.change(&marta.tools, &editor, retitle).await;
    let kept = json!({ "messages": [] });
    editors
        .store_conversation(&editor, Some(kept.clone()))
        .unwrap();
    assert_eq!(editors.stored_conversation(&editor).unwrap(), Some(kept));

    editors.discard(&editor);

    assert!(editors.draft_file(&editor, "index.html").is_none());
    assert!(matches!(
        editors.draft(&editor),
        Err(EditorsError::NotEditing)
    ));
    assert!(matches!(
        editors.stored_conversation(&editor),
        Err(EditorsError::NotEditing)
    ));
    let gone = editors.publish_new_version(&marta.tools, &editor).await;
    assert!(matches!(gone, Err(EditorsError::NotEditing)));
    assert_eq!(page_of(&marta, compra).await, "<h1>Hola</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_runs_on_a_copy_of_the_tools_data_that_nothing_leaves() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let editors = Editors::default();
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
    editors
        .change(&marta.tools, &editor, async |attempt| {
            attempt.write_file(
                None,
                "rules/topics/items/ops/add-item/validate.js",
                "export function validate(op) { return op.payload.text.trim().length > 1; }",
            )
        })
        .await;
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);
    let refused = write_shown(&editors, &editor, json!({ "text": "b" })).await;
    assert!(matches!(refused, Err(EditorsError::SimulatedBackend(_))));

    // Being done publishes the files. What was written in the editor went
    // nowhere: the tool has what it had.
    editors
        .publish_new_version(&marta.tools, &editor)
        .await
        .unwrap();
    marta.tools.open(compra).await.unwrap();
    let only_pomes = [(marta.author(), "pomes".to_string())];
    until_items(&marta, compra, &[(marta.author(), "pomes")]).await;
    assert_eq!(read_items(&marta, compra).await, only_pomes);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_is_a_tool_once_the_person_is_done() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    let opened = editors.create(&marta.tools, "  Compra ").await.unwrap();
    assert_eq!(
        (
            opened.mode,
            editors.draft(&opened.editor_id).unwrap().name.as_str()
        ),
        (EditorMode::Creating, "Compra")
    );
    let editor = opened.editor_id;
    let called = editors
        .call(&editor, DraftBackend::Shown, "manifest", &[])
        .await;
    assert_eq!(called.unwrap()["name"], "Compra");
    assert!(marta.tools.installed_tools().await.is_empty());

    // The first request gives it rules, which the draft runs on at once.
    editors
        .change(&marta.tools, &editor, async |attempt| {
            let topic = "rules/topics/items";
            attempt.write_file(None, &format!("{topic}/topic.json"), r#"{ "private": false }"#)?;
            attempt.write_file(
                None, &format!("{topic}/ops/add-item/schema.json"),
                r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
            )?;
            attempt.write_file(
                None, &format!("{topic}/ops/add-item/validate.js"),
                "export function validate(op) { return op.payload.text.length > 0; }",
            )
        })
        .await;
    write_shown(&editors, &editor, json!({ "text": "pomes" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);
    assert!(marta.tools.installed_tools().await.is_empty());

    let tool_id = editors.create_tool(&marta.tools, &editor).await.unwrap();
    // It is Marta's, begins with the rules it was given, and has no data.
    let tool = marta.tools.compiled_tool(tool_id).await.unwrap();
    assert_eq!(tool.genesis().author, marta.author());
    assert_eq!(tool.name(), "Compra");
    assert_eq!(tool.genesis().rules, tool.rules_hash());
    assert!(
        !tool
            .bundle()
            .files()
            .keys()
            .any(|path| path.starts_with(HISTORY_DIR))
    );
    add_item(&marta, tool_id, "llet").await;
    until_items(&marta, tool_id, &[(marta.author(), "llet")]).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_says_whether_it_changed_and_whether_anything_was_made_of_it() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    let editor = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    let opened = editors.draft(&editor).unwrap();
    assert_eq!(
        (opened.name.as_str(), opened.changed, opened.blank),
        ("Eina nova", false, true)
    );
    // A new tool's first change starts it from an example.
    let request = "una llista".to_string();
    let begun = editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    assert!(begun.opening.contains("copy_from_repository"));
    editors.drop_attempt(&editor);

    // Named, nothing is made of it yet.
    editors.rename(&editor, "Compra").await.unwrap();
    let named = editors.draft(&editor).unwrap();
    assert_eq!(
        (named.name.as_str(), named.changed, named.blank),
        ("Compra", true, true)
    );
    assert_ne!(named.files, opened.files);

    editors
        .change(&marta.tools, &editor, async |attempt| {
            attempt.write_file(None, "ui/index.html", "<h1>Compra</h1>")
        })
        .await;
    let made = editors.draft(&editor).unwrap();
    assert!(made.changed && !made.blank, "{made:?}");
    assert_eq!(made.name, "Compra");
    assert_ne!(made.files, named.files);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_and_left_alone_never_exists() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    assert!(editors.create(&marta.tools, " ").await.is_err());
    let editor = editors
        .create(&marta.tools, "Compra")
        .await
        .unwrap()
        .editor_id;

    let nothing_made = editors.create_tool(&marta.tools, &editor).await;

    assert!(matches!(nothing_made, Err(EditorsError::Refused(_))));
    assert!(marta.tools.installed_tools().await.is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_and_discarded_was_only_ever_in_its_editor() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    let editor = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    editors.rename(&editor, "Compra").await.unwrap();

    editors.discard(&editor);

    assert!(marta.tools.installed_tools().await.is_empty());
    assert!(marta.network_dirs().is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_is_made_with_the_name_it_was_given_last() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    let editor = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;

    assert!(editors.rename(&editor, " ").await.is_err());
    let kept = editors.rename(&editor, " Compra ").await.unwrap();
    assert_eq!(kept, "Compra");
    let called = editors
        .call(&editor, DraftBackend::Shown, "manifest", &[])
        .await;
    assert_eq!(called.unwrap()["name"], "Compra");
    let tool_id = editors.create_tool(&marta.tools, &editor).await.unwrap();
    let tool = marta.tools.compiled_tool(tool_id).await.unwrap();
    assert_eq!(tool.name(), "Compra");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_author_tries_a_change_request_on_the_newest_version_and_accepts_it() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    marta.tools.close(compra).await;
    let node = joan.tools.open(joans).await.unwrap();
    until("Marta's version reaches Joan", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    joan.tools.close(joans).await;
    let editors = Editors::default();
    let joans_editor = editors.open(&joan.tools, joans).await.unwrap().editor_id;
    editors.change(&joan.tools, &joans_editor, retitle).await;
    editors
        .create_change_request(&joan.tools, &joans_editor)
        .await
        .unwrap();
    // Only an editor trying a change request has one to describe.
    let refused = editors
        .begin_attempt(&joan.tools, &joans_editor, AgentRequest::Description)
        .await;
    assert!(matches!(refused, Err(EditorsError::NotEditing)));

    // Meanwhile Marta changes the same title her own way.
    let martas_editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    assert!(matches!(
        editors
            .begin_attempt(&marta.tools, &martas_editor, AgentRequest::Description)
            .await,
        Err(EditorsError::Refused(_))
    ));
    editors
        .change(&marta.tools, &martas_editor, async |attempt| {
            attempt.edit_file(None, "ui/index.html", "Hola", "Mercat")
        })
        .await;
    editors
        .publish_new_version(&marta.tools, &martas_editor)
        .await
        .unwrap();

    let change_request = until("the change request reaches Marta", async || {
        marta.tools.open(compra).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        marta.tools.close(compra).await;
        let waiting = marta.tools.change_requests_to_answer(compra).await.unwrap();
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
    assert_eq!(editors.draft(&editor).unwrap().conflicts, ["ui/index.html"]);

    // The coding agent says what it does from its files.
    let described = editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Description)
        .await
        .unwrap();
    assert!(described.opening.contains("## ui/index.html"));
    assert!(described.opening.contains("<h1>Llista</h1>"));
    assert!(!editors.commit(&editor).await.unwrap().changed);

    let resolving = editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Resolution)
        .await
        .unwrap();
    assert!(resolving.opening.contains("<h1>Mercat</h1>"));
    // Only once.
    assert!(editors.draft(&editor).unwrap().conflicts.is_empty());
    editors
        .work_on_attempt(&editor, async |attempt| {
            attempt.edit_file(None, "ui/index.html", "Mercat", "Llista del Mercat")
        })
        .await
        .unwrap();
    assert!(editors.commit(&editor).await.unwrap().changed);
    assert_eq!(
        draft(&editors, &editor, "index.html"),
        "<h1>Llista del Mercat</h1>"
    );

    editors
        .accept_change_request(&marta.tools, &editor)
        .await
        .unwrap();
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista del Mercat</h1>");
    until("accepting closes it", async || {
        let waiting = marta.tools.change_requests_to_answer(compra).await.unwrap();
        waiting.is_empty().then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}

const MADE_UP: &str = r#"{ "items": [{ "type": "add-item", "payload": { "text": "exemple" } }] }"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_render_never_has_the_persons_data() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list().scenarios(MADE_UP)).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let items = [json!("items"), json!("")];
    // Only an attempt's files are rendered.
    editors
        .call(&editor, DraftBackend::Rendered, "topic", &items)
        .await
        .unwrap_err();
    assert_eq!(editors.rendered_file(&editor, "index.html").await, None);

    let request = "un títol més clar".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    editors.work_on_attempt(&editor, retitle).await.unwrap();
    let page = editors.rendered_file(&editor, "index.html").await.unwrap();
    assert_eq!(page, b"<h1>Llista</h1>");
    let topic = editors
        .call(&editor, DraftBackend::Rendered, "topic", &items)
        .await
        .unwrap();
    let topic = topic.as_str().unwrap();
    let args = [
        json!(topic),
        json!("add-item"),
        json!({ "text": "llet" }),
        json!({}),
    ];
    editors
        .call(&editor, DraftBackend::Rendered, "createOperation", &args)
        .await
        .unwrap();
    let rendered = items_in(&editors, &editor, DraftBackend::Rendered, topic).await;
    assert_eq!(rendered, ["exemple", "llet"]);
    assert_eq!(shown_items(&editors, &editor).await, ["pomes"]);

    // Files changed since are rendered on data of their own.
    let renamed =
        async |attempt: &mut Attempt| attempt.edit_file(None, "ui/index.html", "Llista", "Mercat");
    editors.work_on_attempt(&editor, renamed).await.unwrap();
    let rendered = items_in(&editors, &editor, DraftBackend::Rendered, topic).await;
    assert_eq!(rendered, ["exemple"]);
    marta.close().await;
}

const LISTS_ITEMS: &str = "export function call(input, ctx) {
    const topic = ctx.topic('items');
    const items = ctx.allLogsForTopic(topic)
        .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
        .map(op => op.payload.text);
    return { items };
}";

/// What the coding agent does for "show here what is in my list": gives the
/// list a function, and the tool being edited the same as an external one.
async fn call_the_list(attempt: &mut Attempt, list: ToolId) -> Result<(), AttemptError> {
    call_the_list_as(attempt, list, "items").await
}

async fn call_the_list_as(
    attempt: &mut Attempt,
    list: ToolId,
    name_there: &str,
) -> Result<(), AttemptError> {
    let mut items = definition("items", json!({ "readOnlyHint": true }));
    items["outputSchema"]["examples"] = json!([{ "items": ["oli"] }]);
    let items = items.to_string();
    attempt.write_file(None, "external-functions/items.json", &items)?;
    attempt.write_file(
        Some(list),
        &format!("functions/{name_there}/definition.json"),
        &items,
    )?;
    attempt.write_file(
        Some(list),
        &format!("functions/{name_there}/index.js"),
        LISTS_ITEMS,
    )
}

async fn items_of_other_tools(
    editors: &Editors,
    editor: &str,
    draft_backend: DraftBackend,
) -> Value {
    let args = [json!("items"), json!({})];
    let answers = editors.call(editor, draft_backend, "callAll", &args).await;
    answers.unwrap()[0]["output"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn another_tool_gets_the_function_that_the_edited_one_calls() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list().scenarios(MADE_UP)).await;
    add_item(&marta, compra, "pa").await;
    marta.tools.close(compra).await;
    let summary = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, summary).await.unwrap().editor_id;

    let request = "que digui què hi ha a la compra".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    let working = editors.work_on_attempt(&editor, async |attempt| {
        assert!(
            attempt
                .list_tools()
                .contains(&format!("{compra} \"Compra\""))
        );
        // The rest of another tool is not for here.
        let elsewhere = attempt.edit_file(Some(compra), "ui/index.html", "Hola", "Adéu");
        assert!(matches!(elsewhere, Err(AttemptError::NotAnAddition(_))));
        call_the_list(attempt, compra).await
    });
    working.await.unwrap();
    // Nothing here is the person's: neither what the code runs on...
    let tried = editors.try_function(&editor, Some(compra), "items", json!({}));
    assert_eq!(tried.await.unwrap(), json!({ "items": ["exemple"] }));
    let failing = editors.work_on_attempt(&editor, async |attempt| {
        attempt.failing_check(nothing_wrong()).await
    });
    assert_eq!(failing.await.unwrap(), None);
    // ...nor what the draft gets of another tool.
    let made_up = json!({ "items": ["oli"] });
    let rendered = items_of_other_tools(&editors, &editor, DraftBackend::Rendered).await;
    assert_eq!(rendered, made_up);
    assert!(editors.commit(&editor).await.unwrap().changed);

    let shown = items_of_other_tools(&editors, &editor, DraftBackend::Shown).await;
    assert_eq!(shown, made_up);

    let shown = editors.draft(&editor).unwrap();
    let changed = ChangedToolInfo {
        name: "Compra".to_string(),
        is_author: true,
    };
    assert_eq!(shown.changed_tools, [changed]);
    editors
        .publish_new_version(&marta.tools, &editor)
        .await
        .unwrap();
    assert_eq!(
        marta
            .tools
            .compiled_tool(compra)
            .await
            .unwrap()
            .functions()
            .len(),
        1
    );
    assert_eq!(
        marta
            .tools
            .compiled_tool(summary)
            .await
            .unwrap()
            .external_functions()
            .len(),
        1
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_function_for_someone_elses_tool_is_suggested_to_them() {
    let relay = MemRelay::default();
    let (marta, joan) = (Device::new(&relay).await, Device::new(&relay).await);
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    let node = joan.tools.open(joans).await.unwrap();
    until("Marta's version reaches Joan", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    joan.tools.close(joans).await;
    let summary = joan.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor = editors.open(&joan.tools, summary).await.unwrap().editor_id;

    editors
        .change(&joan.tools, &editor, async |attempt| {
            call_the_list(attempt, joans).await
        })
        .await;
    assert!(!editors.draft(&editor).unwrap().changed_tools[0].is_author);
    editors
        .publish_new_version(&joan.tools, &editor)
        .await
        .unwrap();

    // His own is saved; hers waits for her.
    assert!(
        joan.tools
            .compiled_tool(joans)
            .await
            .unwrap()
            .functions()
            .is_empty()
    );
    let asked = joan.tools.my_newest_change_request(joans).await.unwrap();
    assert!(asked.is_some());
    joan.close().await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_changed_from_the_editor_of_another_is_saved_alone() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list()).await;
    let summary = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    editors
        .change(&marta.tools, &editor, async |attempt| {
            call_the_list(attempt, compra).await?;
            attempt.delete_file(None, "external-functions/items.json")
        })
        .await;

    let nothing_of_its_own = editors.publish_new_version(&marta.tools, &editor).await;
    assert!(matches!(nothing_of_its_own, Err(EditorsError::Refused(_))));
    assert!(
        marta
            .tools
            .compiled_tool(compra)
            .await
            .unwrap()
            .functions()
            .is_empty()
    );

    let saved = editors
        .save_other_tools(&marta.tools, &editor)
        .await
        .unwrap();
    let list = ChangedToolInfo {
        name: "Compra".to_string(),
        is_author: true,
    };
    assert_eq!(saved, [list]);
    assert_eq!(
        marta
            .tools
            .compiled_tool(compra)
            .await
            .unwrap()
            .functions()
            .len(),
        1
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attempt_dropped_leaves_the_other_tools_as_they_were() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list()).await;
    let summary = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    let request = "que digui què hi ha a la compra".to_string();
    editors
        .begin_attempt(&marta.tools, &editor, AgentRequest::Change { request })
        .await
        .unwrap();
    let working = editors.work_on_attempt(&editor, async |attempt| {
        call_the_list(attempt, compra).await
    });
    working.await.unwrap();

    editors.drop_attempt(&editor);

    assert!(!editors.draft(&editor).unwrap().changed);
    let saved = editors
        .save_other_tools(&marta.tools, &editor)
        .await
        .unwrap();
    assert_eq!(saved, []);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_another_tool_gets_goes_onto_its_newest_version() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list()).await;
    let summary = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    let give_it = async |attempt: &mut Attempt| call_the_list(attempt, compra).await;
    editors.change(&marta.tools, &editor, give_it).await;

    // Its page changed since: both stay.
    let page = shopping_list().ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .publish_new_version(compra, page.bundle())
        .await
        .unwrap();
    let nothing = async |_: &mut Attempt| Ok(());
    editors.change(&marta.tools, &editor, nothing).await;
    assert_eq!(editors.draft(&editor).unwrap().changed_tools.len(), 1);

    // The same function was given to it otherwise: that can't be decided here.
    let another = definition("items", json!({}));
    let function = shopping_list().function("items", &another, LISTS_ITEMS);
    marta
        .tools
        .publish_new_version(compra, function.bundle())
        .await
        .unwrap();
    let refused = editors.publish_new_version(&marta.tools, &editor).await;
    assert!(
        matches!(refused, Err(EditorsError::ToolChangedSince(_))),
        "{refused:?}"
    );

    // A question leaves it as it was, to be refused again.
    let question = "què diu el títol?".to_string();
    let asked = AgentRequest::Question { question };
    editors
        .begin_attempt(&marta.tools, &editor, asked)
        .await
        .unwrap();
    editors.commit(&editor).await.unwrap();
    assert!(
        editors
            .publish_new_version(&marta.tools, &editor)
            .await
            .is_err()
    );

    // Asked for again, the model is told, and starts from what the tool has
    // now. That one stays as it is.
    let request = "torna-hi".to_string();
    let asked = AgentRequest::Change { request };
    let begun = editors
        .begin_attempt(&marta.tools, &editor, asked)
        .await
        .unwrap();
    assert!(begun.opening.contains("\"Compra\" for this one is gone"));
    let again = editors.work_on_attempt(&editor, async |attempt| {
        let refused = call_the_list(attempt, compra).await;
        assert!(matches!(refused, Err(AttemptError::NotAnAddition(_))));
        call_the_list_as(attempt, compra, "items-of-the-list").await?;
        attempt.failing_check(nothing_wrong()).await
    });
    assert_eq!(again.await.unwrap(), None);
    editors.commit(&editor).await.unwrap();
    editors
        .publish_new_version(&marta.tools, &editor)
        .await
        .unwrap();
    let list = marta.tools.compiled_tool(compra).await.unwrap();
    assert!(!list.functions()["items"].definition.is_read_only());
    assert!(
        list.functions()["items-of-the-list"]
            .definition
            .is_read_only()
    );
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_keeps_what_its_tool_got_since() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let editor = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    editors.change(&marta.tools, &editor, retitle).await;

    // Another tool's editor gave it a function, and its title changed too.
    let items = definition("items", json!({ "readOnlyHint": true }));
    let since = shopping_list()
        .function("items", &items, LISTS_ITEMS)
        .ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .publish_new_version(compra, since.bundle())
        .await
        .unwrap();

    editors
        .publish_new_version(&marta.tools, &editor)
        .await
        .unwrap();
    let list = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(list.functions().len(), 1);
    assert_eq!(list.ui_file("index.html").unwrap(), b"<h1>Llista</h1>");
    marta.close().await;
}
