use serde_json::{Value, json};
use tool::{
    HISTORY_DIR, ToolId,
    api::ApiCall,
    testing::{TestTool, definition},
};
use tool_editor::{Attempt, AttemptError, RenderOutcome, RenderReport};

use super::{
    AgentRequest, ChangedToolInfo, CommitOutcome, Editor, EditorMode, Editors, EditorsError,
};
use tool_store::RequestState;
use tools_runtime::{
    CustomizationState, ToolsRuntime,
    testing::{
        Device, MemRelay, add_item, page_of, read_items, reopen_on_newer_version, shopping_list,
        until, until_items,
    },
};

#[derive(Clone, Copy)]
enum Backend {
    Shown,
    Rendered,
}

impl Editor {
    async fn call(
        &self,
        backend: Backend,
        method: &str,
        args: &[Value],
    ) -> Result<Value, EditorsError> {
        let call = ApiCall::parse(method, args).map_err(EditorsError::Refused)?;
        let answered = match backend {
            Backend::Shown => self.answer_draft(call).await?,
            Backend::Rendered => self.answer_render(call).await?,
        };
        Ok(answered.value)
    }

    async fn change(
        &self,
        tools: &ToolsRuntime,
        work: impl AsyncFnOnce(&mut Attempt) -> Result<(), AttemptError>,
    ) -> CommitOutcome {
        let request = "a change".to_string();
        let begun = self
            .begin_attempt(tools, AgentRequest::Change { request })
            .await
            .unwrap();
        assert!(begun.opening.starts_with("Change request: a change"));
        self.work_on_attempt(work).await.unwrap();
        let failing =
            self.work_on_attempt(async |attempt| attempt.failing_check(nothing_wrong()).await);
        assert_eq!(failing.await.unwrap(), None);
        self.commit().await.unwrap()
    }
}

fn nothing_wrong() -> RenderOutcome {
    RenderOutcome::Rendered(RenderReport::default())
}

async fn retitle(attempt: &mut Attempt) -> Result<(), AttemptError> {
    attempt.edit_file(None, "ui/index.html", "Hola", "Llista")
}

fn draft(editor: &Editor, path: &str) -> String {
    String::from_utf8(editor.draft_file(path).unwrap()).unwrap()
}

async fn items_topic(editor: &Editor) -> String {
    let topic = editor
        .call(Backend::Shown, "topic", &[json!("items"), json!("")])
        .await;
    topic.unwrap().as_str().unwrap().to_string()
}

async fn items_in(editor: &Editor, backend: Backend, topic: &str) -> Vec<String> {
    let logs = editor
        .call(backend, "allLogsForTopic", &[json!(topic)])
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
        let ops = editor.call(backend, "getLog", &whole_log).await.unwrap();
        for op in ops.as_array().unwrap() {
            texts.push(op["payload"]["text"].as_str().unwrap().to_string());
        }
    }
    texts.sort();
    texts
}

async fn shown_items(editor: &Editor) -> Vec<String> {
    let topic = items_topic(editor).await;
    items_in(editor, Backend::Shown, &topic).await
}

async fn write_shown(editor: &Editor, payload: Value) -> Result<Value, EditorsError> {
    let topic = items_topic(editor).await;
    let args = [json!(topic), json!("add-item"), payload, json!({})];
    editor.call(Backend::Shown, "createOperation", &args).await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_draft_reads_what_the_tool_had_and_what_each_call_added() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();

    assert_eq!(shown_items(&editor).await, ["pomes"]);
    write_shown(&editor, json!({ "text": "llet" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editor).await, ["llet", "pomes"]);

    write_shown(&editor, json!({ "text": "" }))
        .await
        .unwrap_err();
    assert_eq!(shown_items(&editor).await, ["llet", "pomes"]);

    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_draft_becomes_the_tools_newest_version_when_done() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let opened = editors.open(&marta.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(
        (opened.mode, editor.shown_draft().name.as_str()),
        (EditorMode::Editing, "Compra")
    );
    assert_eq!(draft(&editor, "index.html"), "<h1>Hola</h1>");
    assert!(editor.draft_file("genesis.json").is_none());

    let committed = editor.change(&marta.tools, retitle).await;

    assert!(committed.changed);
    assert_eq!(draft(&editor, "index.html"), "<h1>Llista</h1>");
    assert_eq!(page_of(&marta, compra).await, "<h1>Hola</h1>");

    let publish = async |editor: &Editor| editor.publish_new_version(&marta.tools, "").await;
    editors
        .close_once_handed_in(&opened.editor_id, publish)
        .await
        .unwrap();
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista</h1>");
    let tool = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(tool.genesis().author, marta.author());
    assert!(editors.get(&opened.editor_id).is_err());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_draft_proposed_runs_for_them_and_goes_to_the_author() {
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
    let opened = editors.open(&joan.tools, joans).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(opened.mode, EditorMode::Customizing);

    editor.change(&marta.tools, retitle).await;
    editor
        .change(&marta.tools, async |attempt| {
            attempt.write_file(None, "ui/style.css", "h1 { color: green }")
        })
        .await;
    let not_the_author = editor.publish_new_version(&joan.tools, "").await;
    assert!(matches!(not_the_author, Err(EditorsError::Refused(_))));
    editor.create_change_request(&joan.tools, "").await.unwrap();

    // It runs for Joan at once, as his customization.
    assert_eq!(page_of(&joan, joans).await, "<h1>Llista</h1>");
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
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let request = "un títol més clar".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    editor.work_on_attempt(retitle).await.unwrap();
    let (started, has_started) = tokio::sync::oneshot::channel();
    let working = tokio::spawn({
        let editor = editor.clone();
        async move {
            let never_done = async |_: &mut Attempt| {
                started.send(()).unwrap();
                std::future::pending().await
            };
            editor.work_on_attempt::<()>(never_done).await
        }
    });
    has_started.await.unwrap();
    let from_outside = std::future::pending::<()>();
    let waiting = editor.wait_for_attempt(from_outside);

    let (waited, ()) = tokio::join!(waiting, async { editor.drop_attempt() });

    assert!(matches!(waited, Err(EditorsError::Stopped)));
    assert!(matches!(working.await.unwrap(), Err(EditorsError::Stopped)));
    assert_eq!(draft(&editor, "index.html"), "<h1>Hola</h1>");
    let gone = editor.work_on_attempt(async |attempt| attempt.list_files(None));
    assert!(matches!(gone.await, Err(EditorsError::NoAttempt)));
    assert!(matches!(
        editor.commit().await,
        Err(EditorsError::NoAttempt)
    ));

    let question = "què diu el títol?".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Question { question })
        .await
        .unwrap();
    let read = editor.work_on_attempt(async |attempt| attempt.read_file(None, "ui/index.html"));
    assert_eq!(read.await.unwrap(), "<h1>Hola</h1>");
    assert!(!editor.commit().await.unwrap().changed);
    let nothing_changed = editor.publish_new_version(&marta.tools, "").await;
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
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let request = "un títol més clar".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    editor.work_on_attempt(retitle).await.unwrap();

    let question = "què diu el títol?".to_string();
    let begun = editor
        .begin_attempt(&marta.tools, AgentRequest::Question { question })
        .await;

    assert!(
        begun
            .unwrap()
            .opening
            .starts_with("Question: què diu el títol?")
    );
    let read = editor.work_on_attempt(async |attempt| attempt.read_file(None, "ui/index.html"));
    assert_eq!(read.await.unwrap(), "<h1>Hola</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_renamed_while_a_change_runs_keeps_its_name() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let request = "un títol més clar".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    editor.work_on_attempt(retitle).await.unwrap();

    assert_eq!(editor.rename("Mercat").await.unwrap(), "Mercat");
    assert_eq!(editor.shown_draft().name, "Mercat");
    editor.commit().await.unwrap();

    let shown = editor.shown_draft();
    assert_eq!(shown.name, "Mercat");
    assert_eq!(draft(&editor, "index.html"), "<h1>Llista</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_discarded_draft_is_gone() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    editor.change(&marta.tools, retitle).await;
    let kept = json!({ "messages": [] });
    editor.store_conversation(Some(kept.clone()));
    assert_eq!(editor.stored_conversation(), Some(kept));

    editors.discard(&editor_id);

    assert!(matches!(
        editors.get(&editor_id),
        Err(EditorsError::NotEditing)
    ));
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
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();

    assert_eq!(shown_items(&editor).await, ["pomes"]);
    write_shown(&editor, json!({ "text": "a" })).await.unwrap();
    write_shown(&editor, json!({ "text": "llet" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editor).await, ["a", "llet", "pomes"]);

    // What was written under the old rules is gone; the copy never is.
    editor
        .change(&marta.tools, async |attempt| {
            attempt.write_file(
                None,
                "rules/topics/items/ops/add-item/validate.js",
                "export function validate(op) { return op.payload.text.trim().length > 1; }",
            )
        })
        .await;
    assert_eq!(shown_items(&editor).await, ["pomes"]);
    let refused = write_shown(&editor, json!({ "text": "b" })).await;
    assert!(matches!(refused, Err(EditorsError::SimulatedBackend(_))));

    editor.publish_new_version(&marta.tools, "").await.unwrap();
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
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(
        (opened.mode, editor.shown_draft().name.as_str()),
        (EditorMode::Creating, "Compra")
    );
    let called = editor.call(Backend::Shown, "manifest", &[]).await;
    assert_eq!(called.unwrap()["name"], "Compra");
    assert!(marta.tools.installed_tools().await.is_empty());

    editor
        .change(&marta.tools, async |attempt| {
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
    write_shown(&editor, json!({ "text": "pomes" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editor).await, ["pomes"]);
    assert!(marta.tools.installed_tools().await.is_empty());

    let tool_id = editor.create_tool(&marta.tools, "").await.unwrap();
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
    let editor_id = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let opened = editor.shown_draft();
    assert_eq!(
        (opened.name.as_str(), opened.changed, opened.blank),
        ("Eina nova", false, true)
    );
    let request = "una llista".to_string();
    let begun = editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    assert!(begun.opening.contains("copy_from_repository"));
    editor.drop_attempt();

    editor.rename("Compra").await.unwrap();
    let named = editor.shown_draft();
    assert_eq!(
        (named.name.as_str(), named.changed, named.blank),
        ("Compra", true, true)
    );
    assert_ne!(named.files_hash, opened.files_hash);

    editor
        .change(&marta.tools, async |attempt| {
            attempt.write_file(None, "ui/index.html", "<h1>Compra</h1>")
        })
        .await;
    let made = editor.shown_draft();
    assert!(made.changed && !made.blank, "{made:?}");
    assert_eq!(made.name, "Compra");
    assert_ne!(made.files_hash, named.files_hash);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_and_left_alone_never_exists() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    assert!(editors.create(&marta.tools, " ").await.is_err());
    let editor_id = editors
        .create(&marta.tools, "Compra")
        .await
        .unwrap()
        .editor_id;

    let create = async |editor: &Editor| editor.create_tool(&marta.tools, "").await;
    let nothing_made = editors.close_once_handed_in(&editor_id, create).await;

    assert!(matches!(nothing_made, Err(EditorsError::Refused(_))));
    assert!(editors.get(&editor_id).is_ok());
    assert!(marta.tools.installed_tools().await.is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_and_discarded_was_only_ever_in_its_editor() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    let editor_id = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    let editor = editors.get(&editor_id).unwrap();
    editor.rename("Compra").await.unwrap();

    editors.discard(&editor_id);

    assert!(marta.tools.installed_tools().await.is_empty());
    assert!(marta.network_dirs().is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_made_from_nothing_is_made_with_the_name_it_was_given_last() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let editors = Editors::default();
    let editor_id = editors
        .create(&marta.tools, "Eina nova")
        .await
        .unwrap()
        .editor_id;
    let editor = editors.get(&editor_id).unwrap();

    assert!(editor.rename(" ").await.is_err());
    let kept = editor.rename(" Compra ").await.unwrap();
    assert_eq!(kept, "Compra");
    let called = editor.call(Backend::Shown, "manifest", &[]).await;
    assert_eq!(called.unwrap()["name"], "Compra");
    let tool_id = editor.create_tool(&marta.tools, "").await.unwrap();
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
    let joans_editor_id = editors.open(&joan.tools, joans).await.unwrap().editor_id;
    let joans_editor = editors.get(&joans_editor_id).unwrap();
    joans_editor.change(&joan.tools, retitle).await;
    joans_editor
        .create_change_request(&joan.tools, "")
        .await
        .unwrap();
    let martas_editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let martas_editor = editors.get(&martas_editor_id).unwrap();
    assert!(matches!(
        martas_editor
            .begin_attempt(
                &marta.tools,
                AgentRequest::Description {
                    language: "Catalan".into()
                }
            )
            .await,
        Err(EditorsError::Refused(_))
    ));
    martas_editor
        .change(&marta.tools, async |attempt| {
            attempt.edit_file(None, "ui/index.html", "Hola", "Mercat")
        })
        .await;
    martas_editor
        .publish_new_version(&marta.tools, "")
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
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(opened.mode, EditorMode::TryingRequest);
    assert_eq!(draft(&editor, "index.html"), "<h1>Mercat</h1>");
    assert_eq!(editor.shown_draft().conflicts, ["ui/index.html"]);

    let described = editor
        .begin_attempt(
            &marta.tools,
            AgentRequest::Description {
                language: "Catalan".into(),
            },
        )
        .await
        .unwrap();
    assert!(described.opening.contains("## ui/index.html"));
    assert!(described.opening.contains("<h1>Llista</h1>"));
    assert!(!editor.commit().await.unwrap().changed);

    let resolving = editor
        .begin_attempt(&marta.tools, AgentRequest::Resolution)
        .await
        .unwrap();
    assert!(resolving.opening.contains("<h1>Mercat</h1>"));
    assert!(editor.shown_draft().conflicts.is_empty());
    editor
        .work_on_attempt(async |attempt| {
            attempt.edit_file(None, "ui/index.html", "Mercat", "Llista del Mercat")
        })
        .await
        .unwrap();
    assert!(editor.commit().await.unwrap().changed);
    assert_eq!(draft(&editor, "index.html"), "<h1>Llista del Mercat</h1>");

    editor
        .accept_change_request(&marta.tools, "")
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
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let items = [json!("items"), json!("")];
    editor
        .call(Backend::Rendered, "topic", &items)
        .await
        .unwrap_err();
    assert_eq!(editor.rendered_file("index.html").await, None);

    let request = "un títol més clar".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    editor.work_on_attempt(retitle).await.unwrap();
    let page = editor.rendered_file("index.html").await.unwrap();
    assert_eq!(page, b"<h1>Llista</h1>");
    let topic = editor
        .call(Backend::Rendered, "topic", &items)
        .await
        .unwrap();
    let topic = topic.as_str().unwrap();
    let args = [
        json!(topic),
        json!("add-item"),
        json!({ "text": "llet" }),
        json!({}),
    ];
    editor
        .call(Backend::Rendered, "createOperation", &args)
        .await
        .unwrap();
    let rendered = items_in(&editor, Backend::Rendered, topic).await;
    assert_eq!(rendered, ["exemple", "llet"]);
    assert_eq!(shown_items(&editor).await, ["pomes"]);

    let renamed =
        async |attempt: &mut Attempt| attempt.edit_file(None, "ui/index.html", "Llista", "Mercat");
    editor.work_on_attempt(renamed).await.unwrap();
    let rendered = items_in(&editor, Backend::Rendered, topic).await;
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

async fn items_of_other_tools(editor: &Editor, backend: Backend) -> Value {
    let args = [json!("items"), json!({})];
    let answers = editor.call(backend, "callAll", &args).await;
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
    let editor_id = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();

    let request = "que digui què hi ha a la compra".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    let working = editor.work_on_attempt(async |attempt| {
        assert!(
            attempt
                .list_tools()
                .contains(&format!("{compra} \"Compra\""))
        );
        let elsewhere = attempt.edit_file(Some(compra), "ui/index.html", "Hola", "Adéu");
        assert!(matches!(elsewhere, Err(AttemptError::NotAnAddition(_))));
        call_the_list(attempt, compra).await
    });
    working.await.unwrap();
    let tried = editor.try_function(Some(compra), "items", json!({}));
    assert_eq!(tried.await.unwrap(), json!({ "items": ["exemple"] }));
    let failing =
        editor.work_on_attempt(async |attempt| attempt.failing_check(nothing_wrong()).await);
    assert_eq!(failing.await.unwrap(), None);
    let made_up = json!({ "items": ["oli"] });
    let rendered = items_of_other_tools(&editor, Backend::Rendered).await;
    assert_eq!(rendered, made_up);
    assert!(editor.commit().await.unwrap().changed);

    let shown = items_of_other_tools(&editor, Backend::Shown).await;
    assert_eq!(shown, made_up);

    let shown = editor.shown_draft();
    let changed = ChangedToolInfo {
        name: "Compra".to_string(),
        is_author: true,
    };
    assert_eq!(shown.changed_other_tools, [changed]);
    editor.publish_new_version(&marta.tools, "").await.unwrap();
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
    let editor_id = editors.open(&joan.tools, summary).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();

    editor
        .change(&joan.tools, async |attempt| {
            call_the_list(attempt, joans).await
        })
        .await;
    assert!(!editor.shown_draft().changed_other_tools[0].is_author);
    editor
        .publish_new_version(&joan.tools, "Marta's list gets a function.")
        .await
        .unwrap();

    assert!(
        joan.tools
            .compiled_tool(joans)
            .await
            .unwrap()
            .functions()
            .is_empty()
    );
    let asked = joan.tools.my_change_requests(joans).await.unwrap();
    assert_eq!(asked[0].summary, "Marta's list gets a function.");
    joan.close().await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_changed_from_the_editor_of_another_is_saved_alone() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list()).await;
    let summary = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    editor
        .change(&marta.tools, async |attempt| {
            call_the_list(attempt, compra).await?;
            attempt.delete_file(None, "external-functions/items.json")
        })
        .await;

    let nothing_of_its_own = editor.publish_new_version(&marta.tools, "").await;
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

    let saved = editor.save_other_tools(&marta.tools, "").await.unwrap();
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
    let editor_id = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let request = "que digui què hi ha a la compra".to_string();
    editor
        .begin_attempt(&marta.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    let working = editor.work_on_attempt(async |attempt| call_the_list(attempt, compra).await);
    working.await.unwrap();

    editor.drop_attempt();

    assert!(!editor.shown_draft().changed);
    let saved = editor.save_other_tools(&marta.tools, "").await.unwrap();
    assert_eq!(saved, []);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_another_tool_gets_goes_onto_its_newest_version() {
    let marta = Device::new(&MemRelay::default()).await;
    let compra = marta.create(shopping_list()).await;
    let summary = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, summary).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    let give_it = async |attempt: &mut Attempt| call_the_list(attempt, compra).await;
    editor.change(&marta.tools, give_it).await;

    let page = shopping_list().ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .publish_new_version(compra, page.bundle())
        .await
        .unwrap();
    let nothing = async |_: &mut Attempt| Ok(());
    editor.change(&marta.tools, nothing).await;
    assert_eq!(editor.shown_draft().changed_other_tools.len(), 1);

    let another = definition("items", json!({}));
    let function = shopping_list().function("items", &another, LISTS_ITEMS);
    marta
        .tools
        .publish_new_version(compra, function.bundle())
        .await
        .unwrap();
    let refused = editor.publish_new_version(&marta.tools, "").await;
    assert!(
        matches!(refused, Err(EditorsError::ToolChangedSince(_))),
        "{refused:?}"
    );

    let question = "què diu el títol?".to_string();
    let asked = AgentRequest::Question { question };
    editor.begin_attempt(&marta.tools, asked).await.unwrap();
    editor.commit().await.unwrap();
    assert!(editor.publish_new_version(&marta.tools, "").await.is_err());

    let request = "torna-hi".to_string();
    let asked = AgentRequest::Change { request };
    let begun = editor.begin_attempt(&marta.tools, asked).await.unwrap();
    assert!(begun.opening.contains("\"Compra\" for this one is gone"));
    let again = editor.work_on_attempt(async |attempt| {
        let refused = call_the_list(attempt, compra).await;
        assert!(matches!(refused, Err(AttemptError::NotAnAddition(_))));
        call_the_list_as(attempt, compra, "items-of-the-list").await?;
        attempt.failing_check(nothing_wrong()).await
    });
    assert_eq!(again.await.unwrap(), None);
    editor.commit().await.unwrap();
    editor.publish_new_version(&marta.tools, "").await.unwrap();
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
    let editor_id = editors.open(&marta.tools, compra).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();
    editor.change(&marta.tools, retitle).await;

    let items = definition("items", json!({ "readOnlyHint": true }));
    let since = shopping_list()
        .function("items", &items, LISTS_ITEMS)
        .ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .publish_new_version(compra, since.bundle())
        .await
        .unwrap();

    editor.publish_new_version(&marta.tools, "").await.unwrap();
    let list = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(list.functions().len(), 1);
    assert_eq!(list.ui_file("index.html").unwrap(), b"<h1>Llista</h1>");
    marta.close().await;
}

/// Marta's shopping list on Joan's device too, with her version arrived there.
async fn joan_has_martas_list() -> (Device, Device, ToolId) {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    assert_eq!(joan.install_shared(marta.share(compra).await).await, compra);
    marta.tools.close(compra).await;
    let node = joan.tools.open(compra).await.unwrap();
    until("Marta's version reaches Joan", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    joan.tools.close(compra).await;
    (marta, joan, compra)
}

async fn customization_of(device: &Device, tool_id: ToolId) -> Option<CustomizationState> {
    device.tools.tool_info(tool_id).await.unwrap().customization
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_elses_draft_customized_runs_at_once_and_goes_to_nobody() {
    let (marta, joan, compra) = joan_has_martas_list().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    editor.change(&joan.tools, retitle).await;
    assert!(!editor.shown_draft().changes_rules);

    editor.customize(&joan.tools).await.unwrap();
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista</h1>");
    let customized = customization_of(&joan, compra).await;
    assert_eq!(customized, Some(CustomizationState::Applied));
    assert!(
        joan.tools
            .my_change_requests(compra)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(page_of(&marta, compra).await, "<h1>Hola</h1>");

    // Edited again, it begins from the customization.
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(opened.mode, EditorMode::Customizing);
    assert_eq!(draft(&editor, "index.html"), "<h1>Llista</h1>");
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_to_the_rules_can_only_be_proposed_and_runs_for_nobody() {
    let (marta, joan, compra) = joan_has_martas_list().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    let validate = "rules/topics/items/ops/add-item/validate.js";
    let stricter = "export function validate(op) { return op.payload.text.length > 1; }";
    editor
        .change(&joan.tools, async |attempt| {
            attempt.write_file(None, validate, stricter)
        })
        .await;
    assert!(editor.shown_draft().changes_rules);

    let refused = editor.customize(&joan.tools).await;
    assert!(matches!(refused, Err(EditorsError::Refused(_))));
    editor
        .create_change_request(&joan.tools, "Més d'una lletra.")
        .await
        .unwrap();
    assert_eq!(customization_of(&joan, compra).await, None);
    let running = joan.tools.compiled_tool(compra).await.unwrap();
    assert_ne!(running.bundle().files()[validate], stricter.as_bytes());
    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    assert_eq!(mine.len(), 1);
    assert!(mine[0].changes_rules);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_diverged_customization_is_merged_in_the_editor_and_replaces_its_proposal() {
    let (marta, joan, compra) = joan_has_martas_list().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    editor.change(&joan.tools, retitle).await;
    editor
        .create_change_request(&joan.tools, "Llista.")
        .await
        .unwrap();
    let first = joan.tools.my_change_requests(compra).await.unwrap()[0].hash;
    let greeting = shopping_list().ui("index.html", "<h1>Bon dia</h1>");
    marta
        .tools
        .publish_new_version(compra, greeting.bundle())
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    let diverged = customization_of(&joan, compra).await;
    assert_eq!(diverged, Some(CustomizationState::Diverged));

    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(opened.mode, EditorMode::MergingCustomization);
    assert_eq!(draft(&editor, "index.html"), "<h1>Bon dia</h1>");
    assert_eq!(editor.shown_draft().conflicts, ["ui/index.html"]);
    let not_merged = editor.customize(&joan.tools).await;
    assert!(matches!(not_merged, Err(EditorsError::Refused(_))));

    let language = "Catalan".to_string();
    let merging = editor
        .begin_attempt(&joan.tools, AgentRequest::CustomizationMerge { language })
        .await
        .unwrap();
    assert!(merging.opening.contains("<h1>Llista</h1>"));
    editor
        .work_on_attempt(async |attempt| {
            attempt.edit_file(None, "ui/index.html", "Bon dia", "Bon dia, llista")
        })
        .await
        .unwrap();
    let failing =
        editor.work_on_attempt(async |attempt| attempt.failing_check(nothing_wrong()).await);
    assert_eq!(failing.await.unwrap(), None);
    assert!(editor.commit().await.unwrap().changed);
    assert!(editor.shown_draft().conflicts.is_empty());

    editor
        .create_change_request(&joan.tools, "Bon dia, llista.")
        .await
        .unwrap();
    let applied = customization_of(&joan, compra).await;
    assert_eq!(applied, Some(CustomizationState::Applied));
    assert_eq!(page_of(&joan, compra).await, "<h1>Bon dia, llista</h1>");
    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    let mine: Vec<_> = mine.iter().map(|it| (it.hash, it.state)).collect();
    assert_eq!(mine.len(), 1);
    assert_ne!(mine[0].0, first);
    assert_eq!(mine[0].1, RequestState::Waiting);
    marta.close().await;
    joan.close().await;
}

async fn until_versions_reach(device: &Device, tool_id: ToolId) {
    let node = device.tools.open(tool_id).await.unwrap();
    until("the author's version arrives", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    device.tools.close(tool_id).await;
}

/// Two of Marta's shopping lists, both on Joan's device too.
async fn joan_has_two_of_martas_tools() -> (Device, Device, ToolId, ToolId) {
    let (marta, joan, compra) = joan_has_martas_list().await;
    let resum = marta.create(shopping_list().name("Resum")).await;
    assert_eq!(joan.install_shared(marta.share(resum).await).await, resum);
    marta.tools.close(resum).await;
    until_versions_reach(&joan, resum).await;
    (marta, joan, compra, resum)
}

async fn functions_of(device: &Device, tool_id: ToolId) -> usize {
    let tool = device.tools.compiled_tool(tool_id).await.unwrap();
    tool.functions().len()
}

async fn my_requests_to(device: &Device, tool_id: ToolId) -> usize {
    let mine = device.tools.my_change_requests(tool_id).await.unwrap();
    mine.len()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_runs_at_once_with_the_other_tools_it_changed_and_goes_to_their_authors() {
    let (marta, joan, compra, resum) = joan_has_two_of_martas_tools().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, resum).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    editor
        .change(&joan.tools, async |attempt| {
            call_the_list(attempt, compra).await
        })
        .await;
    assert!(!editor.shown_draft().changes_rules);

    editor
        .create_change_request(&joan.tools, "Resum de la compra.")
        .await
        .unwrap();
    // The summary calls the list, which has what it calls.
    for tool_id in [resum, compra] {
        let customized = customization_of(&joan, tool_id).await;
        assert_eq!(customized, Some(CustomizationState::Applied));
        assert_eq!(my_requests_to(&joan, tool_id).await, 1);
    }
    assert_eq!(functions_of(&joan, compra).await, 1);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proposal_with_other_rules_runs_none_of_the_tools_it_changes() {
    let (marta, joan, compra, resum) = joan_has_two_of_martas_tools().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    let validate = "rules/topics/items/ops/add-item/validate.js";
    let stricter = "export function validate(op) { return op.payload.text.length > 1; }";
    editor
        .change(&joan.tools, async |attempt| {
            attempt.write_file(None, validate, stricter)?;
            call_the_list(attempt, resum).await
        })
        .await;
    assert!(editor.shown_draft().changes_rules);
    let refused = editor.customize(&joan.tools).await;
    assert!(matches!(refused, Err(EditorsError::Refused(_))));

    editor
        .create_change_request(&joan.tools, "Més d'una lletra.")
        .await
        .unwrap();
    for tool_id in [compra, resum] {
        assert_eq!(customization_of(&joan, tool_id).await, None);
        assert_eq!(my_requests_to(&joan, tool_id).await, 1);
    }
    assert_eq!(functions_of(&joan, resum).await, 0);
    marta.close().await;
    joan.close().await;
}

/// Joan's retitled list, after Marta changed the same title: it diverged, and its
/// editor is open to merge it.
async fn joans_diverged_customization(proposed: bool) -> (Device, Device, ToolId, Editors, String) {
    let (marta, joan, compra) = joan_has_martas_list().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    editor.change(&joan.tools, retitle).await;
    if proposed {
        editor.create_change_request(&joan.tools, "Llista.").await
    } else {
        editor.customize(&joan.tools).await
    }
    .unwrap();
    let greeting = shopping_list().ui("index.html", "<h1>Bon dia</h1>");
    marta
        .tools
        .publish_new_version(compra, greeting.bundle())
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    assert_eq!(opened.mode, EditorMode::MergingCustomization);
    let editor = editors.get(&opened.editor_id).unwrap();
    let shown = editor.shown_draft();
    assert_eq!(shown.merged_customization_has_waiting_proposals, proposed);
    (marta, joan, compra, editors, opened.editor_id)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_that_failed_is_merged_by_what_the_person_asks_for_next() {
    let (marta, joan, compra, editors, editor_id) = joans_diverged_customization(false).await;
    let editor = editors.get(&editor_id).unwrap();
    let question = "què diu?".to_string();
    let asked = AgentRequest::Question { question };
    editor.begin_attempt(&joan.tools, asked).await.unwrap();
    editor.commit().await.unwrap();
    assert!(!editor.shown_draft().customization_is_merged);
    let not_merged = editor.customize(&joan.tools).await;
    assert!(matches!(not_merged, Err(EditorsError::Refused(_))));

    // The merge asked for as the editor opened was stopped: the person asks.
    let request = "posa-hi els dos títols".to_string();
    editor
        .begin_attempt(&joan.tools, AgentRequest::Change { request })
        .await
        .unwrap();
    editor
        .work_on_attempt(async |attempt| {
            attempt.edit_file(None, "ui/index.html", "Bon dia", "Bon dia, llista")
        })
        .await
        .unwrap();
    assert!(
        editor
            .work_on_attempt(async |attempt| Ok(attempt.is_unchecked()))
            .await
            .unwrap()
    );
    let failing =
        editor.work_on_attempt(async |attempt| attempt.failing_check(nothing_wrong()).await);
    assert_eq!(failing.await.unwrap(), None);
    editor.commit().await.unwrap();
    let shown = editor.shown_draft();
    assert!(shown.customization_is_merged);
    assert!(shown.conflicts.is_empty());

    editor.customize(&joan.tools).await.unwrap();
    let applied = customization_of(&joan, compra).await;
    assert_eq!(applied, Some(CustomizationState::Applied));
    assert_eq!(page_of(&joan, compra).await, "<h1>Bon dia, llista</h1>");
    marta.close().await;
    joan.close().await;
}

async fn merge_by_asking(
    editor: &Editor,
    tools: &ToolsRuntime,
    work: impl AsyncFnOnce(&mut Attempt) -> Result<(), AttemptError>,
) {
    let language = "Catalan".to_string();
    let asked = AgentRequest::CustomizationMerge { language };
    editor.begin_attempt(tools, asked).await.unwrap();
    editor.work_on_attempt(work).await.unwrap();
    let failing =
        editor.work_on_attempt(async |attempt| attempt.failing_check(nothing_wrong()).await);
    assert_eq!(failing.await.unwrap(), None);
    editor.commit().await.unwrap();
    assert!(editor.shown_draft().customization_is_merged);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_into_other_rules_goes_to_the_author_and_the_authors_version_runs_meanwhile() {
    let (marta, joan, compra, editors, editor_id) = joans_diverged_customization(false).await;
    let editor = editors.get(&editor_id).unwrap();
    let validate = "rules/topics/items/ops/add-item/validate.js";
    let stricter = "export function validate(op) { return op.payload.text.length > 1; }";
    merge_by_asking(&editor, &joan.tools, async |attempt| {
        attempt.edit_file(None, "ui/index.html", "Bon dia", "Bon dia, llista")?;
        attempt.write_file(None, validate, stricter)
    })
    .await;
    assert!(editor.shown_draft().changes_rules);

    editor
        .create_change_request(&joan.tools, "Més d'una lletra.")
        .await
        .unwrap();
    assert_eq!(customization_of(&joan, compra).await, None);
    assert_eq!(page_of(&joan, compra).await, "<h1>Bon dia</h1>");
    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    assert!(mine[0].changes_rules);
    assert_eq!(mine[0].state, RequestState::Waiting);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_into_just_the_authors_version_takes_back_what_was_proposed() {
    let (marta, joan, compra, editors, editor_id) = joans_diverged_customization(true).await;
    assert_eq!(my_requests_to(&joan, compra).await, 1);
    let editor = editors.get(&editor_id).unwrap();
    // Her title says it all.
    merge_by_asking(&editor, &joan.tools, async |_| Ok(())).await;
    assert!(!editor.shown_draft().changed);

    editor.customize(&joan.tools).await.unwrap();
    assert_eq!(customization_of(&joan, compra).await, None);
    assert_eq!(my_requests_to(&joan, compra).await, 0);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_tool_whose_customization_diverged_is_merged_before_it_changes_again() {
    let (marta, joan, compra, resum) = joan_has_two_of_martas_tools().await;
    let editors = Editors::default();
    let opened = editors.open(&joan.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    editor.change(&joan.tools, retitle).await;
    editor
        .create_change_request(&joan.tools, "Llista.")
        .await
        .unwrap();
    let greeting = shopping_list().ui("index.html", "<h1>Bon dia</h1>");
    marta
        .tools
        .publish_new_version(compra, greeting.bundle())
        .await
        .unwrap();
    reopen_on_newer_version(&joan, compra).await;
    let diverged = customization_of(&joan, compra).await;
    assert_eq!(diverged, Some(CustomizationState::Diverged));

    let opened = editors.open(&joan.tools, resum).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    editor
        .change(&joan.tools, async |attempt| {
            call_the_list(attempt, compra).await
        })
        .await;
    let refused = editor.create_change_request(&joan.tools, "Resum.").await;
    assert!(
        matches!(&refused, Err(EditorsError::CustomizationToMergeFirst(name)) if name == "Compra"),
        "{refused:?}"
    );
    let refused = editor.customize(&joan.tools).await;
    assert!(matches!(
        refused,
        Err(EditorsError::CustomizationToMergeFirst(_))
    ));
    assert_eq!(customization_of(&joan, compra).await, diverged);
    assert_eq!(customization_of(&joan, resum).await, None);
    let mine = joan.tools.my_change_requests(compra).await.unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].state, RequestState::Waiting);
    marta.close().await;
    joan.close().await;
}
