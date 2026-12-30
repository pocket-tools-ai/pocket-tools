use serde_json::{Value, json};
use tool::{
    Manifest, Message, Problem, ProblemKind, Tool, ToolError, ToolLanguage,
    testing::{TestTool, definition},
};

fn language(code: &str) -> ToolLanguage {
    code.parse().unwrap()
}

fn songbook_manifest() -> Value {
    json!({
        "name": "Cançoner",
        "icon": "icon.svg",
        "language": "ca",
        "httpRequestDomains": { "lrclib.net": "trobar la lletra de les cançons" },
        "translations": {
            "en": {
                "name": "Songbook",
                "httpRequestPurposes": { "lrclib.net": "find the lyrics of the songs" }
            }
        }
    })
}

fn catalan() -> Value {
    json!({ "messages": {
        "add_song": "Afegeix una cançó",
        "added_by": "Afegida per {name}",
        "songs": { "one": "{count} cançó", "other": "{count} cançons" }
    } })
}

fn english() -> Value {
    json!({
        "messages": {
            "add_song": "Add a song",
            "added_by": "Added by {name}",
            "songs": { "one": "One song", "other": "{count} songs" }
        },
        "functionTitles": { "songs": "See the songs", "events": "See what is on each day" }
    })
}

fn songbook(manifest: &Value, catalan: &Value, english: &Value) -> TestTool {
    let titled = |name, title: &str| {
        let mut definition = definition(name, json!({ "readOnlyHint": true }));
        definition["title"] = json!(title);
        definition
    };
    TestTool::new()
        .file("manifest.json", manifest.to_string())
        .file("translations/ca.json", catalan.to_string())
        .file("translations/en.json", english.to_string())
        .function(
            "songs",
            &titled("songs", "Veure les cançons"),
            "export function call() { return {}; }",
        )
        .external_function("events", &titled("events", "Veure què hi ha cada dia"))
}

fn problems(tool: TestTool) -> Vec<Problem> {
    let read = tool
        .bundle()
        .made_by_fictional_author("the author")
        .compile();
    match read {
        Ok(_) => Vec::new(),
        Err(ToolError(problems)) => problems,
    }
}

fn problems_with_english(change: impl FnOnce(&mut Value)) -> Vec<Problem> {
    let mut english = english();
    change(&mut english);
    problems(songbook(&songbook_manifest(), &catalan(), &english))
}

fn problems_with_manifest(change: impl FnOnce(&mut Value)) -> Vec<Problem> {
    let mut manifest = songbook_manifest();
    change(&mut manifest);
    problems(songbook(&manifest, &catalan(), &english()))
}

fn problem(file: &str, kind: ProblemKind) -> Problem {
    Problem {
        file: file.to_string(),
        kind,
    }
}

fn compiled_songbook() -> Tool {
    songbook(&songbook_manifest(), &catalan(), &english()).compile()
}

#[test]
fn a_tool_has_its_texts_in_each_of_its_languages() {
    let tool = compiled_songbook();
    let (catalan, english) = (language("ca"), language("en"));
    let domain = "lrclib.net".parse().unwrap();
    let text = |language, key: &str| tool.translation(language).unwrap().messages[key].clone();

    assert_eq!(tool.manifest().name_in(&catalan), "Cançoner");
    assert_eq!(tool.manifest().name_in(&english), "Songbook");
    let purpose = |language| {
        let purpose = tool.manifest().http_request_purpose_in(language, &domain);
        purpose.unwrap().to_string()
    };
    assert_eq!(purpose(&catalan), "trobar la lletra de les cançons");
    assert_eq!(purpose(&english), "find the lyrics of the songs");
    assert_eq!(
        text(&english, "add_song"),
        Message::Text("Add a song".to_string())
    );
    let title = |language, name| tool.function_title_in(language, name);
    assert_eq!(title(&catalan, "songs"), Some("Veure les cançons"));
    assert_eq!(title(&english, "songs"), Some("See the songs"));
    assert_eq!(title(&catalan, "events"), Some("Veure què hi ha cada dia"));
    assert_eq!(title(&english, "events"), Some("See what is on each day"));
    assert_eq!(title(&english, "none"), None);
}

#[test]
fn each_person_reads_the_first_of_their_languages_the_tool_has() {
    let manifest: Manifest = serde_json::from_value(json!({
        "name": "Cançoner",
        "icon": "icon.svg",
        "language": "ca",
        "translations": { "en": {}, "pt": {}, "pt-BR": {} }
    }))
    .unwrap();
    for (preferred, read) in [
        (vec!["en"], "en"),
        (vec!["en-GB", "ca-ES"], "en"),
        (vec!["fr-FR", "en-US"], "en"),
        (vec!["ca_ES"], "ca"),
        (vec!["ca-ES-valencia", "en"], "ca"),
        (vec!["pt-BR"], "pt-BR"),
        (vec!["pt-PT"], "pt"),
        (vec!["fr"], "ca"),
        (vec![], "ca"),
    ] {
        let language = manifest.language_for(&preferred).unwrap().as_str();
        assert_eq!(language, read, "{preferred:?}");
    }
}

#[test]
fn a_tool_without_a_language_is_as_its_code_says() {
    let tool = TestTool::new().name("Compra").compile();
    assert_eq!(tool.manifest().language_for(&["en"]), None);
    assert_eq!(tool.manifest().name_in(&language("en")), "Compra");
}

#[test]
fn a_renamed_tool_is_called_the_same_in_every_language() {
    let manifest = compiled_songbook().manifest().clone();
    let english = language("en");

    assert_eq!(manifest.clone().renamed("Cançoner"), manifest);

    let renamed = manifest.renamed("Cantem");
    assert_eq!(renamed.name_in(&english), "Cantem");
    let domain = "lrclib.net".parse().unwrap();
    let purpose = renamed.http_request_purpose_in(&english, &domain).unwrap();
    assert_eq!(purpose.to_string(), "find the lyrics of the songs");
    let written = serde_json::to_value(&renamed).unwrap();
    assert_eq!(
        problems(songbook(&written, &catalan(), &self::english())),
        []
    );
}

#[test]
fn another_language_leaves_the_rules_as_they_were() {
    let words = |tool: TestTool| {
        tool.public_topic("words")
            .op(
                "words",
                "add-word",
                r#"{ "type": "object" }"#,
                "export function validate() { return true; }",
            )
            .compile()
            .rules_hash()
    };
    assert_eq!(
        words(TestTool::new()),
        words(songbook(&songbook_manifest(), &catalan(), &english()))
    );
}

#[test]
fn every_language_has_the_texts_of_the_original_and_no_others() {
    let found = problems_with_english(|english| {
        let messages = english["messages"].as_object_mut().unwrap();
        let text = messages.remove("add_song").unwrap();
        messages.insert("new_song".to_string(), text);
        english["functionTitles"] = json!({ "songs": "See the songs" });
    });
    let in_english = |kind| problem("translations/en.json", kind);
    assert_eq!(
        found,
        [
            in_english(ProblemKind::NotTranslated("the message add_song".into())),
            in_english(ProblemKind::TranslatesNothing(
                "the message new_song".into()
            )),
            in_english(ProblemKind::NotTranslated(
                "the title of the function events".into()
            )),
        ]
    );

    let found = problems_with_manifest(|manifest| {
        manifest["translations"]["en"]["httpRequestPurposes"] = json!({ "genius.com": "sing" });
    });
    let in_manifest = |kind| problem("manifest.json", kind);
    assert_eq!(
        found,
        [
            in_manifest(ProblemKind::NotTranslated(
                "the purpose of lrclib.net in en".into()
            )),
            in_manifest(ProblemKind::TranslatesNothing(
                "the purpose of genius.com in en".into()
            )),
        ]
    );
}

#[test]
fn a_translated_message_is_given_the_same_values() {
    let found = problems_with_english(|english| {
        english["messages"]["added_by"] = json!("Added by {person}");
        english["messages"]["songs"] = json!("{count} songs");
    });
    let in_english = |kind| problem("translations/en.json", kind);
    assert_eq!(
        found,
        [
            in_english(ProblemKind::PlaceholdersDiffer("added_by".into())),
            in_english(ProblemKind::PluralDiffers("songs".into())),
        ]
    );
}

#[test]
fn what_is_translated_reads_as_the_original_must() {
    let unnamed = problems_with_manifest(|manifest| {
        manifest["translations"]["en"]["name"] = json!(" ");
    });
    assert_eq!(unnamed, [problem("manifest.json", ProblemKind::NotAName)]);

    let untitled = problems_with_english(|english| {
        english["functionTitles"]["songs"] = json!("");
    });
    let expected = problem("translations/en.json", ProblemKind::NotATitle);
    assert_eq!(untitled, [expected]);
}

#[test]
fn the_manifest_and_the_files_have_the_same_languages() {
    let not_said = problems_with_manifest(|manifest| {
        manifest.as_object_mut().unwrap().remove("language");
    });
    let expected = problem("manifest.json", ProblemKind::NoOriginalLanguage);
    assert_eq!(not_said, [expected]);

    let only_in_files = problems_with_manifest(|manifest| {
        manifest.as_object_mut().unwrap().remove("translations");
    });
    let expected = problem("translations/en.json", ProblemKind::LanguageNotInManifest);
    assert_eq!(only_in_files, [expected]);

    let whole = || songbook(&songbook_manifest(), &catalan(), &english());
    for path in ["translations/ca.json", "translations/en.json"] {
        let missing = problems(whole().without(path));
        assert_eq!(missing, [problem(path, ProblemKind::MissingFile)]);
    }

    let misnamed = problems(whole().file("translations/english.json", "{}"));
    assert!(matches!(
        misnamed[..],
        [Problem {
            kind: ProblemKind::InvalidLanguage(_),
            ..
        }]
    ));
}

#[test]
fn the_original_language_is_written_once() {
    let mut catalan = catalan();
    catalan["functionTitles"] = json!({ "songs": "Les cançons" });
    let found = problems(songbook(&songbook_manifest(), &catalan, &english()));
    let expected = problem("translations/ca.json", ProblemKind::OriginalTranslated);
    assert_eq!(found, [expected]);

    let found = problems_with_manifest(|manifest| {
        manifest["translations"]["ca"] = manifest["translations"]["en"].clone();
    });
    let expected = problem("manifest.json", ProblemKind::OriginalTranslated);
    assert_eq!(found, [expected]);
}
