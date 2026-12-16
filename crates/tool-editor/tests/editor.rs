use std::{collections::BTreeMap, sync::Arc, time::Duration};

use serde_json::{Value, json};
use tool::{Author, GenesisNonce, Tool, ToolBundle};
use tool_editor::{
    Block, Draft, Editor, EditorError, NotRendered, PageFinding, RenderReport, Role,
    scripted::{Scripted, ScriptedRenderer, Sent, asks, says},
};

const VALIDATE: &str = "topics/items/ops/add-item/validate.js";

/// A small shopping list somebody made: `add-item` needs some text.
fn shopping_list() -> Arc<Tool> {
    let files: BTreeMap<String, Vec<u8>> = [
        ("manifest.json", r#"{ "name": "Compra", "icon": "icon.svg" }"#),
        ("icon.svg", "<svg/>"),
        ("index.html", "<h1>Hola</h1>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }"#,
        ),
        (
            VALIDATE,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect();
    let nonce = GenesisNonce::from([0xbb; 16]);
    let bundle = ToolBundle::new(files)
        .unwrap()
        .made_by(Author::stand_in("the author"), nonce);
    Arc::new(bundle.compile().unwrap())
}

fn editing(model: Arc<Scripted>, renderer: Arc<ScriptedRenderer>, running: Arc<Tool>) -> Editor {
    Editor::new(model, renderer, Draft::of(running))
}

fn text_of(files: &ToolBundle, path: &str) -> String {
    String::from_utf8(files.files()[path].clone()).unwrap()
}

fn file(editor: &Editor, path: &str) -> String {
    text_of(editor.draft.files(), path)
}

/// What the tools answered in the last message of a call, with whether each
/// was an error.
fn results(sent: &Sent) -> Vec<(String, bool)> {
    let last = sent.messages.last().unwrap();
    assert_eq!(last.role, Role::User);
    last.content
        .iter()
        .filter_map(|block| match block {
            Block::ToolResult {
                content, is_error, ..
            } => Some((content.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

fn retitle() -> Vec<Block> {
    asks(
        "edit_file",
        json!({ "path": "index.html", "old": "Hola", "new": "Llista" }),
    )
}

#[tokio::test]
async fn a_change_edits_the_draft_and_says_what_changed() {
    let model = Scripted::saying(vec![
        asks("read_file", json!({ "path": "index.html" })),
        retitle(),
        asks("check", json!({})),
        says("El títol ara diu Llista."),
    ]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    let change = editor.request_change("que el títol digui Llista").await;

    let change = change.unwrap();
    assert!(change.changed);
    assert_eq!(change.said, "El títol ara diu Llista.");
    assert_eq!(file(&editor, "index.html"), "<h1>Llista</h1>");
    assert!(editor.draft.is_changed());
    let sent = model.sent();
    assert_eq!(
        sent[0].tools,
        [
            "list_files",
            "read_file",
            "start_from_template",
            "write_file",
            "edit_file",
            "delete_file",
            "check"
        ]
    );
    // It is told the request and the files there are.
    let first = sent[0].messages[0].text();
    assert!(first.starts_with("Change request: que el títol digui Llista"));
    assert!(first.contains("- index.html (13 bytes)"));
    assert_eq!(results(&sent[1]), [("<h1>Hola</h1>".to_string(), false)]);
    let (report, _) = &results(&sent[3])[0];
    assert_eq!(
        serde_json::from_str::<Value>(report).unwrap()["valid"],
        true
    );
}

#[tokio::test]
async fn a_change_is_not_done_until_it_passes_the_check() {
    let model = Scripted::saying(vec![
        asks(
            "write_file",
            json!({ "path": VALIDATE, "contents": "export function validate(op) { return " }),
        ),
        says("Fet."),
        asks(
            "write_file",
            json!({ "path": VALIDATE, "contents": "export function validate(op) { return op.payload.text.length > 1; }" }),
        ),
        says("Ara cal més d'una lletra."),
    ]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    let change = editor.request_change("cal més d'una lletra").await.unwrap();

    assert_eq!(change.said, "Ara cal més d'una lletra.");
    assert!(file(&editor, VALIDATE).contains("length > 1"));
    // It said it was done with rules that do not compile, and was told.
    let told = model.sent()[2].messages.last().unwrap().text();
    assert!(told.starts_with("The check does not pass"));
    assert!(told.contains(VALIDATE));
}

#[tokio::test]
async fn an_error_on_the_page_keeps_a_change_from_being_done() {
    let model = Scripted::saying(vec![
        retitle(),
        asks("check", json!({})),
        says("Fet."),
        says("Ara sí."),
    ]);
    let broken = RenderReport {
        errors: vec![PageFinding {
            kind: "uncaught-exception".to_string(),
            at: "app.js:1".to_string(),
            message: "items is not defined".to_string(),
        }],
        layout: vec![PageFinding {
            kind: "covers-text".to_string(),
            at: "a.fab".to_string(),
            message: "it covers \"Res encara\"".to_string(),
        }],
        outline: vec!["h1 \"Llista\" 0,0 390×44".to_string()],
    };
    let renderer = ScriptedRenderer::showing(Ok(broken));
    let mut editor = editing(model.clone(), renderer.clone(), shopping_list());

    let checking = editor.request_change("que el títol digui Llista");
    // The model's own check sees the page as the change has it so far.
    let check_seen = async {
        while model.sent().len() < 3 {
            tokio::task::yield_now().await;
        }
        renderer.from_now_on(Ok(RenderReport::default()));
    };
    let (change, ()) = tokio::join!(checking, check_seen);

    assert_eq!(change.unwrap().said, "Ara sí.");
    let rendered = renderer.rendered();
    assert_eq!(text_of(&rendered[0], "index.html"), "<h1>Llista</h1>");
    let sent = model.sent();
    let (report, _) = &results(&sent[2])[0];
    let report: Value = serde_json::from_str(report).unwrap();
    assert_eq!(report["valid"], false);
    assert_eq!(report["problems"][0]["kind"], "uncaught-exception");
    assert_eq!(report["notes"][0]["kind"], "covers-text");
    assert_eq!(report["on_screen"][0], "h1 \"Llista\" 0,0 390×44");
}

#[tokio::test]
async fn a_page_that_never_finishes_keeps_a_change_from_being_done() {
    let model = Scripted::saying(vec![
        retitle(),
        asks("check", json!({})),
        says("Fet."),
        says("Ara sí."),
    ]);
    let renderer = ScriptedRenderer::showing(Err(NotRendered::DidNotFinish { within_seconds: 10 }));
    let mut editor = editing(model.clone(), renderer.clone(), shopping_list());

    let checking = editor.request_change("que el títol digui Llista");
    let check_seen = async {
        while model.sent().len() < 3 {
            tokio::task::yield_now().await;
        }
        renderer.from_now_on(Ok(RenderReport::default()));
    };
    let (change, ()) = tokio::join!(checking, check_seen);

    assert_eq!(change.unwrap().said, "Ara sí.");
    let sent = model.sent();
    let (report, _) = &results(&sent[2])[0];
    let report: Value = serde_json::from_str(report).unwrap();
    assert_eq!(report["valid"], false);
    assert_eq!(report["problems"][0]["kind"], "did-not-finish");
}

#[tokio::test]
async fn a_tool_nothing_could_show_still_passes() {
    let model = Scripted::saying(vec![retitle(), says("Fet.")]);
    let renderer =
        ScriptedRenderer::showing(Err(NotRendered::NothingShowedIt("no window".to_string())));
    let mut editor = editing(model.clone(), renderer, shopping_list());

    let change = editor.request_change("que el títol digui Llista").await;

    assert!(change.unwrap().changed);
}

/// The files of an operation that ticks an item off, with this rule.
fn check_item(validate: &str) -> Vec<Vec<Block>> {
    let file = |path: &str, contents: &str| {
        asks(
            "write_file",
            json!({ "path": format!("topics/items/ops/check-item/{path}"), "contents": contents }),
        )
    };
    vec![
        file(
            "schema.json",
            r#"{ "type": "object", "required": ["item"], "additionalProperties": false, "properties": { "item": { "type": "string", "minLength": 1, "maxLength": 128 } } }"#,
        ),
        file("validate.js", validate),
    ]
}

#[tokio::test]
async fn the_check_tries_the_rules_on_made_up_operations() {
    // The rule compiles, but accepts ticking off an item that is not there.
    let mut script =
        check_item("export function validate(op, ctx) { ctx.get(op.payload.item); return true; }");
    script.push(asks("check", json!({})));
    script.extend(check_item(
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }",
    ));
    script.push(says("Ara es poden marcar les coses com a fetes."));
    let model = Scripted::saying(script);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    let change = editor.request_change("vull marcar coses com a fetes").await;

    assert!(change.unwrap().changed);
    // Its own check told it what the fuzzer found.
    let sent = model.sent();
    let (report, _) = &results(&sent[3])[0];
    let report: Value = serde_json::from_str(report).unwrap();
    assert_eq!(report["valid"], false);
    assert_eq!(report["problems"][0]["kind"], "accepts-missing-reference");
    assert_eq!(report["problems"][0]["at"], "topics/items/ops/check-item");
    // And the change was done only once the rule refused it.
    assert!(file(&editor, "topics/items/ops/check-item/validate.js").contains("item !== null"));
}

#[tokio::test]
async fn a_change_that_never_passes_changes_nothing() {
    let mut script = vec![asks(
        "write_file",
        json!({ "path": VALIDATE, "contents": "not javascript (" }),
    )];
    script.extend((0..40).map(|_| says("Fet.")));
    let model = Scripted::saying(script);
    let mut editor = editing(model, ScriptedRenderer::finding_nothing(), shopping_list());

    let change = editor.request_change("trenca-ho").await;

    assert_eq!(change, Err(EditorError::TooManySteps));
    assert!(file(&editor, VALIDATE).contains("trim()"));
    assert!(!editor.draft.is_changed());
}

#[tokio::test]
async fn a_change_of_the_rules_is_checked_as_the_version_it_would_become() {
    let running = shopping_list();
    let model = Scripted::saying(vec![
        asks(
            "write_file",
            json!({ "path": VALIDATE, "contents": "export function validate(op) { return op.payload.text.length > 1; }" }),
        ),
        asks("check", json!({})),
        says("Fet."),
    ]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        running.clone(),
    );

    editor.request_change("cal més d'una lletra").await.unwrap();

    let (report, _) = &results(&model.sent()[2])[0];
    let report: Value = serde_json::from_str(report).unwrap();
    assert_eq!(report["valid"], true, "{report}");
    // The draft holds the tool's own files; its past is the app's to add.
    let next = editor.draft.files().clone().as_version_after(&running);
    let next = next.compile().unwrap();
    assert_eq!(next.network_id(), running.network_id());
    assert_eq!(next.earlier_rules().count(), 1);
}

#[tokio::test]
async fn a_question_reads_and_cannot_change() {
    let model = Scripted::saying(vec![
        asks(
            "write_file",
            json!({ "path": "index.html", "contents": "<h1>Adéu</h1>" }),
        ),
        asks("read_file", json!({ "path": "index.html" })),
        says("Diu Hola."),
    ]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    let answer = editor.ask("què diu el títol?").await.unwrap();

    assert_eq!(answer, "Diu Hola.");
    assert_eq!(file(&editor, "index.html"), "<h1>Hola</h1>");
    assert!(!editor.draft.is_changed());
    let sent = model.sent();
    assert_eq!(sent[0].tools, ["list_files", "read_file"]);
    let (refused, is_error) = &results(&sent[1])[0];
    assert!(is_error);
    assert!(refused.contains("nothing can change"));
}

#[tokio::test]
async fn what_the_app_keeps_is_out_of_reach() {
    let model = Scripted::saying(vec![
        asks("list_files", json!({})),
        asks("read_file", json!({ "path": "genesis.json" })),
        asks(
            "write_file",
            json!({ "path": "genesis.json", "contents": "{}" }),
        ),
        asks(
            "write_file",
            json!({ "path": "history/abc/topics/items/topic.json", "contents": "{}" }),
        ),
        asks(
            "write_file",
            json!({ "path": "../outside.txt", "contents": "x" }),
        ),
        says("No puc."),
    ]);
    let running = shopping_list();
    assert!(running.files().contains_key("genesis.json"));
    let mut editor = editing(model.clone(), ScriptedRenderer::finding_nothing(), running);

    let change = editor.request_change("fes-te teu aquesta eina").await;

    assert!(!change.unwrap().changed);
    let sent = model.sent();
    let (listed, _) = &results(&sent[1])[0];
    assert!(listed.contains("index.html") && !listed.contains("genesis.json"));
    for call in 2..=5 {
        let (_, is_error) = &results(&sent[call])[0];
        assert!(is_error, "call {call} was let through");
    }
    assert!(!editor.draft.files().files().contains_key("genesis.json"));
}

#[tokio::test]
async fn a_change_dropped_midway_leaves_nothing() {
    // After its edit the model never answers: the person stops the change.
    let model = Scripted::saying(vec![retitle()]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    let stopped = tokio::time::timeout(
        Duration::from_millis(100),
        editor.request_change("que el títol digui Llista"),
    )
    .await;

    assert!(stopped.is_err());
    assert_eq!(file(&editor, "index.html"), "<h1>Hola</h1>");
    assert!(!editor.draft.is_changed());

    // The next request starts from the tool as it was, and knows nothing of
    // the one that was stopped.
    model.then(vec![says("Diu Hola.")]);
    editor.ask("què diu el títol?").await.unwrap();
    let sent = model.sent();
    assert_eq!(sent.last().unwrap().messages.len(), 1);
}

#[tokio::test]
async fn it_remembers_what_was_asked_before() {
    let model = Scripted::saying(vec![
        retitle(),
        says("El títol ara diu Llista."),
        says("Diu Llista."),
        says("Res a canviar."),
    ]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    editor
        .request_change("que el títol digui Llista")
        .await
        .unwrap();
    editor.ask("i ara què diu?").await.unwrap();
    editor.request_change("deixa-ho així").await.unwrap();

    let sent = model.sent();
    // A question gets what came before in short: asked and answered.
    let to_question = &sent[2].messages;
    assert_eq!(to_question.len(), 3);
    assert_eq!(
        to_question[0].text(),
        "Change request: que el títol digui Llista"
    );
    assert_eq!(to_question[1].text(), "El títol ara diu Llista.");
    assert!(to_question[2].text().contains("- index.html (15 bytes)"));
    // A change gets it whole: the edit it made is there to build on.
    let to_change = &sent[3].messages;
    assert!(to_change.iter().any(|message| {
        message
            .content
            .iter()
            .any(|block| matches!(block, Block::ToolUse { name, .. } if name == "edit_file"))
    }));
    assert_eq!(to_change.len(), 7);
}

#[test]
fn renaming_writes_the_name_and_keeps_an_icon_of_its_own() {
    let mut editor = editing(
        Scripted::saying(Vec::new()),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    editor.draft.rename("Llista de la compra").unwrap();

    assert_eq!(editor.draft.name(), "Llista de la compra");
    assert!(editor.draft.is_changed());
    let manifest: Value = serde_json::from_str(&file(&editor, "manifest.json")).unwrap();
    assert_eq!(
        manifest,
        json!({ "name": "Llista de la compra", "icon": "icon.svg" })
    );
    assert_eq!(file(&editor, "icon.svg"), "<svg/>");
}

#[test]
fn a_blank_tools_letter_follows_its_name() {
    let mut editor = making(
        Scripted::saying(Vec::new()),
        ScriptedRenderer::finding_nothing(),
    );

    editor.draft.rename("compra").unwrap();

    assert!(file(&editor, "icon.svg").contains(">C</text>"));
}

#[tokio::test]
async fn the_first_change_names_a_tool_whose_name_holds_its_place() {
    let model = Scripted::saying(vec![
        retitle(),
        says("El títol ara diu Llista."),
        says("Res a canviar."),
    ]);
    let mut editor = Editor::new(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        Draft::of(shopping_list()).with_placeholder_name(),
    );

    editor.request_change("una llista").await.unwrap();
    editor.request_change("deixa-ho així").await.unwrap();

    let sent = model.sent();
    assert!(sent[0].messages[0].text().contains("working name"));
    let last = sent[2].messages.last().unwrap();
    assert!(!last.text().contains("working name"));
}

#[tokio::test]
async fn a_tool_renamed_first_is_not_named_again() {
    let model = Scripted::saying(vec![retitle(), says("El títol ara diu Llista.")]);
    let mut editor = Editor::new(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        Draft::of(shopping_list()).with_placeholder_name(),
    );

    editor.draft.rename("Compres").unwrap();
    let change = editor.request_change("una llista").await.unwrap();

    assert_eq!(change.name, "Compres");
    assert!(!model.sent()[0].messages[0].text().contains("working name"));
}

/// The editor of a tool made just now, still blank.
fn making(model: Arc<Scripted>, renderer: Arc<ScriptedRenderer>) -> Editor {
    let blank = tool_editor::blank("Eina nova").made_by_stand_in("me");
    let made = Arc::new(blank.compile().unwrap());
    Editor::new(model, renderer, Draft::of_a_new_tool(made))
}

#[tokio::test]
async fn a_blank_tool_starts_from_a_template_and_keeps_its_name() {
    let model = Scripted::saying(vec![
        asks("start_from_template", json!({ "template": "app" })),
        says("Ara és una llista."),
    ]);
    let mut editor = making(model.clone(), ScriptedRenderer::finding_nothing());
    editor.draft.rename("Compra").unwrap();

    let change = editor.request_change("una llista").await.unwrap();

    assert!(change.changed);
    assert_eq!(editor.draft.name(), "Compra");
    assert!(file(&editor, "icon.svg").contains(">C</text>"));
    let template = tool_editor::template("app").unwrap();
    let draft = editor.draft.files().files();
    for path in ["app.js", "AGENTS.md", "lib/framework7-bundle.min.js"] {
        assert_eq!(draft[path], template[path], "{path}");
    }
    assert_eq!(draft.len(), template.len());
    let sent = model.sent();
    let Block::Text { text: asked } = &sent[0].messages[0].content[0] else {
        panic!("the request is text");
    };
    assert!(asked.contains("start_from_template"));
    let (answered, is_error) = &results(&sent[1])[0];
    assert!(!is_error);
    assert!(answered.contains("- AGENTS.md ("));
}

#[tokio::test]
async fn a_tool_that_is_something_already_starts_from_no_template() {
    let model = Scripted::saying(vec![
        asks("start_from_template", json!({ "template": "app" })),
        says("No he canviat res."),
    ]);
    let mut editor = editing(
        model.clone(),
        ScriptedRenderer::finding_nothing(),
        shopping_list(),
    );

    let change = editor.request_change("fes-la de nou").await.unwrap();

    assert!(!change.changed);
    let sent = model.sent();
    let Block::Text { text: asked } = &sent[0].messages[0].content[0] else {
        panic!("the request is text");
    };
    assert!(!asked.contains("start_from_template"));
    let (refused, is_error) = &results(&sent[1])[0];
    assert!(is_error);
    assert!(refused.contains("no longer blank"));
}

#[tokio::test]
async fn there_is_no_template_but_the_ones_offered() {
    let model = Scripted::saying(vec![
        asks("start_from_template", json!({ "template": "../crates" })),
        says("No n’hi ha cap."),
    ]);
    let mut editor = making(model.clone(), ScriptedRenderer::finding_nothing());

    let change = editor.request_change("una llista").await.unwrap();

    assert!(!change.changed);
    let (refused, is_error) = &results(&model.sent()[1])[0];
    assert!(is_error);
    assert!(refused.contains("app, game, page"));
}

#[test]
fn every_template_passes_the_check_a_tool_must_pass() {
    for name in tool_editor::TEMPLATE_NAMES {
        let files = ToolBundle::new(tool_editor::template(name).unwrap()).unwrap();
        assert!(files.files().contains_key("AGENTS.md"), "{name}");
        assert!(!files.files().contains_key("genesis.json"), "{name}");
        let checked = tool_fuzzer::report::check(files.made_by_stand_in("me"), 1);
        assert!(checked.valid, "{name}: {:?}", checked.problems);
    }
}
