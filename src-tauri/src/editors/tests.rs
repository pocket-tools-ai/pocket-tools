use serde_json::{Value, json};
use tool::{
    HISTORY_DIR,
    api::ApiCall,
    testing::{TestTool, definition},
};
use tool_editor::{Attempt, AttemptError, RenderOutcome, RenderReport};

use super::{AgentRequest, CommitOutcome, Editor, EditorMode, Editors, EditorsError};
use tools_runtime::{
    ToolsRuntime,
    testing::{
        Device, MemRelay, add_item, break_installed, page_of, read_items, reopen_on_newer_version,
        shopping_list, until, until_items,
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
    attempt.edit_file("ui/index.html", "Hola", "Llista")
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

    let publish = async |editor: &Editor| editor.publish_new_version(&marta.tools).await;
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
async fn someone_elses_draft_goes_to_the_author_and_runs_for_nobody_meanwhile() {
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
    assert_eq!(opened.mode, EditorMode::Proposing);

    editor.change(&marta.tools, retitle).await;
    editor
        .change(&marta.tools, async |attempt| {
            attempt.write_file("ui/style.css", "h1 { color: green }")
        })
        .await;
    let not_the_author = editor.publish_new_version(&joan.tools).await;
    assert!(matches!(not_the_author, Err(EditorsError::Refused(_))));
    editor
        .create_change_request(&joan.tools, "", "")
        .await
        .unwrap();

    assert_eq!(page_of(&joan, joans).await, "<h1>Hola</h1>");
    // Edited again, it begins from the author's version, without what was asked for.
    let again = editors.open(&joan.tools, joans).await.unwrap();
    let again = editors.get(&again.editor_id).unwrap();
    assert_eq!(draft(&again, "index.html"), "<h1>Hola</h1>");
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
    let nothing_changed = editor.publish_new_version(&marta.tools).await;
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
async fn a_draft_is_renamed_from_the_name_the_person_sees() {
    let marta = Device::new(&MemRelay::default()).await;
    let english = ["en"].into_iter().collect();
    marta.tools.set_preferred_languages(english);
    let songbook = shopping_list()
        .file(
            "manifest.json",
            r#"{ "name": "Cançoner", "icon": "icon.svg", "language": "ca", "translations": { "en": { "name": "Songbook" } } }"#,
        )
        .file("translations/ca.json", "{}")
        .file("translations/en.json", "{}");
    let songbook = marta.create(songbook).await;
    let editors = Editors::default();
    let editor_id = editors
        .open(&marta.tools, songbook)
        .await
        .unwrap()
        .editor_id;
    let editor = editors.get(&editor_id).unwrap();
    assert_eq!(editor.shown_draft().name, "Songbook");

    editor.rename("Songbook").await.unwrap();
    assert!(!editor.shown_draft().changed);

    editor.rename("Let's sing").await.unwrap();
    assert_eq!(editor.shown_draft().name, "Let's sing");
    assert_eq!(editor.draft_manifest().await.name, "Let's sing");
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
                "rules/topics/items/ops/add-item/validate.js",
                "export function validate(op) { return op.payload.text.trim().length > 1; }",
            )
        })
        .await;
    assert_eq!(shown_items(&editor).await, ["pomes"]);
    let refused = write_shown(&editor, json!({ "text": "b" })).await;
    assert!(matches!(refused, Err(EditorsError::SimulatedBackend(_))));

    editor.publish_new_version(&marta.tools).await.unwrap();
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
            attempt.write_file(&format!("{topic}/topic.json"), r#"{ "group": false }"#)?;
            attempt.write_file(&format!("{topic}/ops/add-item/schema.json"),
                r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
            )?;
            attempt.write_file(&format!("{topic}/ops/add-item/validate.js"),
                "export function validate(op) { return op.payload.text.length > 0; }",
            )
        })
        .await;
    write_shown(&editor, json!({ "text": "pomes" }))
        .await
        .unwrap();
    assert_eq!(shown_items(&editor).await, ["pomes"]);
    assert!(marta.tools.installed_tools().await.is_empty());

    let tool_id = editor.create_tool(&marta.tools).await.unwrap();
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
            attempt.write_file("ui/index.html", "<h1>Compra</h1>")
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

    let create = async |editor: &Editor| editor.create_tool(&marta.tools).await;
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
    let tool_id = editor.create_tool(&marta.tools).await.unwrap();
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
        .create_change_request(&joan.tools, "", "")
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
            attempt.edit_file("ui/index.html", "Hola", "Mercat")
        })
        .await;
    martas_editor
        .publish_new_version(&marta.tools)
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
            attempt.edit_file("ui/index.html", "Mercat", "Llista del Mercat")
        })
        .await
        .unwrap();
    assert!(editor.commit().await.unwrap().changed);
    assert_eq!(draft(&editor, "index.html"), "<h1>Llista del Mercat</h1>");

    editor.accept_change_request(&marta.tools).await.unwrap();
    assert_eq!(page_of(&marta, compra).await, "<h1>Llista del Mercat</h1>");
    until("accepting closes it", async || {
        let waiting = marta.tools.change_requests_to_answer(compra).await.unwrap();
        waiting.is_empty().then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_versions_published_at_once_are_merged_in_the_editor() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    marta.set_name("Marta").await;
    joan.set_name("Joan").await;
    let compra = marta.create(shopping_list()).await;
    joan.install_shared(marta.share(compra).await).await;
    let let_sync = async |device: &Device| {
        device.tools.open(compra).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        device.tools.close_and_wait(compra).await;
    };
    joan.tools.ask_to_be_author(compra).await.unwrap();
    let request = until("Joan's request reaches Marta", async || {
        let_sync(&marta).await;
        let requests = marta.tools.author_requests(compra).unwrap();
        requests.into_iter().next()
    })
    .await;
    marta
        .tools
        .accept_author(compra, request.hash)
        .await
        .unwrap();
    until("Joan is an author", async || {
        let_sync(&joan).await;
        let about = joan.tools.tool_info(compra).await.unwrap();
        about.is_author.then_some(())
    })
    .await;
    let_sync(&marta).await;
    // Neither hears of the other's before publishing.
    relay.delay_listing_changes(std::time::Duration::from_secs(5));
    for (device, title) in [(&marta, "Mercat"), (&joan, "Llista")] {
        let files = shopping_list().ui("index.html", format!("<h1>{title}</h1>"));
        let publishing = device.tools.publish_new_version(compra, files.bundle());
        publishing.await.unwrap();
    }
    relay.delay_listing_changes(std::time::Duration::ZERO);

    let editors = Editors::default();
    let opened = until("Marta is told there are versions to merge", async || {
        let_sync(&marta).await;
        editors.open_merge(&marta.tools, compra).await.ok()
    })
    .await;
    assert_eq!(opened.mode, EditorMode::Merging);
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(draft(&editor, "index.html"), "<h1>Mercat</h1>");
    assert_eq!(editor.shown_draft().conflicts, ["ui/index.html"]);
    assert!(editor.accept_change_request(&marta.tools).await.is_err());

    editor
        .begin_attempt(&marta.tools, AgentRequest::Resolution)
        .await
        .unwrap();
    editor
        .work_on_attempt(async |attempt| {
            attempt.edit_file("ui/index.html", "Mercat", "Llista del Mercat")
        })
        .await
        .unwrap();
    assert!(editor.commit().await.unwrap().changed);
    editor.publish_merge(&marta.tools).await.unwrap();

    assert_eq!(page_of(&marta, compra).await, "<h1>Llista del Mercat</h1>");
    marta.tools.close_and_wait(compra).await;
    reopen_on_newer_version(&joan, compra).await;
    assert_eq!(page_of(&joan, compra).await, "<h1>Llista del Mercat</h1>");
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
        async |attempt: &mut Attempt| attempt.edit_file("ui/index.html", "Llista", "Mercat");
    editor.work_on_attempt(renamed).await.unwrap();
    let rendered = items_in(&editor, Backend::Rendered, topic).await;
    assert_eq!(rendered, ["exemple"]);
    marta.close().await;
}

const LISTS_ITEMS: &str = "export function query(input, ctx) {
    const topic = ctx.topic('items');
    const items = ctx.allLogsForTopic(topic)
        .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
        .map(op => op.payload.text);
    return { items };
}";

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_calls_a_query_another_tool_already_has() {
    let marta = Device::new(&MemRelay::default()).await;
    let mut items = definition("items", json!({ "readOnlyHint": true }));
    items["outputSchema"]["examples"] = json!([{ "items": ["oli"] }]);
    let list = shopping_list().exported_query("items", &items, LISTS_ITEMS);
    let compra = marta.create(list).await;
    let resum = marta.create(TestTool::new().name("Resum")).await;
    let editors = Editors::default();
    let editor_id = editors.open(&marta.tools, resum).await.unwrap().editor_id;
    let editor = editors.get(&editor_id).unwrap();

    editor
        .change(&marta.tools, async |attempt| {
            let listed = attempt.list_tools();
            assert!(listed.contains(&format!("{compra} \"Compra\"")), "{listed}");
            assert!(listed.contains("has queries/items"), "{listed}");
            let there = attempt.read_file(Some(compra), "queries/items/definition.json")?;
            attempt.write_file("queries/all/external-queries/items.json", &there)?;
            let asks = "export function query(input, ctx) { return ctx.queryTools('items', {}); }";
            attempt.write_file("queries/all/index.js", asks)?;
            let internal = tool::testing::any_definition("all").to_string();
            attempt.write_file("queries/all/definition.json", &internal)
        })
        .await;
    let args = [json!("all"), json!({})];
    let answered = editor.call(Backend::Shown, "query", &args).await.unwrap();
    assert_eq!(answered["output"][0]["output"], json!({ "items": ["oli"] }));

    editor.publish_new_version(&marta.tools).await.unwrap();
    let resum = marta.tools.compiled_tool(resum).await.unwrap();
    assert_eq!(resum.external_definitions().count(), 1);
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
        .exported_query("items", &items, LISTS_ITEMS)
        .ui("index.html", "<h1>Mercat</h1>");
    marta
        .tools
        .publish_new_version(compra, since.bundle())
        .await
        .unwrap();

    editor.publish_new_version(&marta.tools).await.unwrap();
    let list = marta.tools.compiled_tool(compra).await.unwrap();
    assert_eq!(list.queries().len(), 1);
    assert_eq!(list.ui_file("index.html").unwrap(), b"<h1>Llista</h1>");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_tool_opens_on_what_is_wrong_and_works_again_once_repaired() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let manifest = r#"{ "name": "Compra", "icon": "icon.svg", "saidByAnOlderApp": true }"#;
    let broken = shopping_list().file("manifest.json", manifest);
    break_installed(&marta, compra, broken).await;
    let editors = Editors::default();

    let opened = editors.open(&marta.tools, compra).await.unwrap();
    let editor = editors.get(&opened.editor_id).unwrap();
    assert_eq!(opened.mode, EditorMode::Editing);
    let shown = editor.shown_draft();
    assert!(shown.broken);
    assert_eq!(shown.name, "Compra");
    assert!(editor.draft_icon().is_some());
    let language = "Catalan".to_string();
    let diagnosing = editor.begin_attempt(&marta.tools, AgentRequest::Diagnosis { language });
    let begun = diagnosing.await.unwrap();
    assert!(begun.opening.contains("saidByAnOlderApp"));
    assert!(!editor.commit().await.unwrap().changed);

    editor
        .change(&marta.tools, async |attempt| {
            attempt.edit_file("manifest.json", r#", "saidByAnOlderApp": true"#, "")
        })
        .await;

    assert!(!editor.shown_draft().broken);
    assert_eq!(shown_items(&editor).await, ["pomes"]);
    let publish = async |editor: &Editor| editor.publish_new_version(&marta.tools).await;
    editors
        .close_once_handed_in(&opened.editor_id, publish)
        .await
        .unwrap();
    assert!(marta.tools.broken_tools().await.is_empty());
    until_items(&marta, compra, &[(marta.author(), "pomes")]).await;
    let again = editors.open(&marta.tools, compra).await.unwrap();
    let language = "Catalan".to_string();
    let not_broken = editors
        .get(&again.editor_id)
        .unwrap()
        .begin_attempt(&marta.tools, AgentRequest::Diagnosis { language })
        .await;
    assert!(matches!(not_broken, Err(EditorsError::Refused(_))));
    marta.close().await;
}
