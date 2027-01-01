use serde_json::{Value, json};
use tool::{
    Manifest, PreferredLanguages, Problem, ProblemKind, Tool, ToolError,
    testing::{TestTool, definition},
};

fn songbook_manifest() -> Value {
    json!({
        "name": "Cançoner",
        "icon": "icon.svg",
        "language": "ca",
        "externalDomains": { "lrclib.net": "trobar la lletra de les cançons" },
        "translations": {
            "en": {
                "name": "Songbook",
                "externalDomainPurposes": { "lrclib.net": "find the lyrics of the songs" }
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
        "definitionTitles": { "songs": "See the songs", "events": "See what is on each day" }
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
        .query_for_other_tools(
            "songs",
            &titled("songs", "Veure les cançons"),
            "export function query() { return {}; }",
        )
        .external_query(
            "queries/songs",
            "events",
            &titled("events", "Veure què hi ha cada dia"),
        )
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

fn reads(languages: &[&str]) -> PreferredLanguages {
    languages.iter().copied().collect()
}

#[test]
fn a_tool_has_its_texts_in_each_of_its_languages() {
    let tool = compiled_songbook();
    let (catalan, english) = (reads(&["ca-ES"]), reads(&["en-GB"]));

    assert_eq!(tool.name_for(&catalan), "Cançoner");
    assert_eq!(tool.name_for(&english), "Songbook");

    let purpose = |preferred| {
        let manifest = tool.manifest().in_language_for(preferred);
        manifest.external_domains[&"lrclib.net".parse().unwrap()].to_string()
    };
    assert_eq!(purpose(&catalan), "trobar la lletra de les cançons");
    assert_eq!(purpose(&english), "find the lyrics of the songs");

    let songs = tool.queries()["songs"].definition().unwrap();
    let events = tool.external_definitions().next().unwrap().1;
    let title = |preferred, definition| tool.title_for(preferred, definition);
    assert_eq!(title(&catalan, songs), "Veure les cançons");
    assert_eq!(title(&english, songs), "See the songs");
    assert_eq!(title(&catalan, events), "Veure què hi ha cada dia");
    assert_eq!(title(&english, events), "See what is on each day");
}

#[test]
fn a_translation_lists_no_domain_of_its_own() {
    let mut manifest = songbook_manifest();
    manifest["translations"]["en"]["externalDomainPurposes"]["elsewhere.net"] = json!("anything");
    // As read of a tool that isn't compiled, so nobody has said it is wrong.
    let manifest: Manifest = serde_json::from_value(manifest).unwrap();

    let read = manifest.in_language_for(&reads(&["en"]));
    let listed: Vec<String> = read
        .external_domains
        .keys()
        .map(|d| d.to_string())
        .collect();
    assert_eq!(listed, ["lrclib.net"]);
}

#[test]
fn a_message_is_said_with_its_values_and_in_the_plural_form_of_its_count() {
    let tool = compiled_songbook();
    let said = |language, key, values: Value| {
        let texts = tool.texts_for(&reads(&[language]));
        texts.translate(key, values.as_object().unwrap())
    };
    let songs =
        |language, count: Value| said(language, "songs", json!({ "count": count })).unwrap();

    assert_eq!(said("en", "add_song", json!({})).unwrap(), "Add a song");
    let by_marta = said("ca", "added_by", json!({ "name": "Marta {name}" }));
    assert_eq!(by_marta.unwrap(), "Afegida per Marta {name}");
    assert_eq!(
        said("en", "added_by", json!({})).unwrap(),
        "Added by {name}"
    );
    assert_eq!(songs("ca", json!(1)), "1 cançó");
    assert_eq!(songs("ca", json!(0)), "0 cançons");
    assert_eq!(songs("en", json!(1)), "One song");
    assert_eq!(songs("en", json!(1.5)), "1.5 songs");
    assert!(said("en", "songs", json!({})).is_err());
    assert!(said("en", "sing", json!({})).is_err());
}

#[test]
fn each_language_has_plural_forms_of_its_own() {
    let forms = r#"{ "one": "{count} plik", "few": "{count} pliki", "many": "{count} plików", "other": "{count} pliku" }"#;
    let tool = TestTool::new()
        .file(
            "manifest.json",
            r#"{ "name": "Pliki", "icon": "icon.svg", "language": "pl" }"#,
        )
        .file(
            "translations/pl.json",
            format!(r#"{{ "messages": {{ "files": {forms} }} }}"#),
        )
        .compile();
    let texts = tool.texts_for(&reads(&[]));
    for (count, said) in [
        (1, "1 plik"),
        (3, "3 pliki"),
        (5, "5 plików"),
        (22, "22 pliki"),
    ] {
        let values = json!({ "count": count });
        assert_eq!(
            texts
                .translate("files", values.as_object().unwrap())
                .unwrap(),
            said
        );
    }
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
        let language = manifest.language_for(&reads(&preferred)).unwrap().as_str();
        assert_eq!(language, read, "{preferred:?}");
    }
}

#[test]
fn a_tool_without_a_language_is_as_its_code_says() {
    let tool = TestTool::new().name("Compra").compile();
    let texts = tool.texts_for(&reads(&["en"]));
    assert_eq!((texts.language, texts.name.as_str()), (None, "Compra"));
}

#[test]
fn a_renamed_tool_is_called_the_same_in_every_language() {
    let manifest = compiled_songbook().manifest().clone();
    let english = reads(&["en"]);

    assert_eq!(manifest.clone().renamed("Cançoner"), manifest);

    let renamed = manifest.renamed("Cantem");
    assert_eq!(renamed.name_for(&english), "Cantem");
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
        english["definitionTitles"] = json!({ "songs": "See the songs" });
    });
    let in_english = |kind| problem("translations/en.json", kind);
    assert_eq!(
        found,
        [
            in_english(ProblemKind::NotTranslated("the message add_song".into())),
            in_english(ProblemKind::TranslatesNothing(
                "the message new_song".into()
            )),
            in_english(ProblemKind::NotTranslated("the title of events".into())),
        ]
    );

    let found = problems_with_manifest(|manifest| {
        manifest["translations"]["en"]["externalDomainPurposes"] = json!({ "genius.com": "sing" });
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
        english["definitionTitles"]["songs"] = json!("");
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
fn the_manifest_says_the_original_language_once() {
    let found = problems_with_manifest(|manifest| {
        manifest["translations"]["ca"] = manifest["translations"]["en"].clone();
    });
    let expected = problem("manifest.json", ProblemKind::OriginalTranslated);
    assert_eq!(found, [expected]);
}

#[test]
fn a_definition_in_another_language_is_titled_in_the_original_too() {
    let mut catalan = catalan();
    catalan["definitionTitles"] = json!({ "events": "El que hi ha cada dia" });
    let tool = songbook(&songbook_manifest(), &catalan, &english()).compile();
    let events = tool.external_definitions().next().unwrap().1;
    let title = tool.title_for(&reads(&["ca"]), events);
    assert_eq!(title, "El que hi ha cada dia");
}

#[test]
fn code_only_asks_for_messages_the_tool_has() {
    let page = "title(translate('add_song')); title(translate('sing'));";
    let found = problems(songbook(&songbook_manifest(), &catalan(), &english()).ui("app.js", page));
    let expected = problem("ui/app.js", ProblemKind::UnknownMessage("sing".into()));
    assert_eq!(found, [expected]);

    let untranslated = TestTool::new().ui("app.js", page);
    assert_eq!(problems(untranslated), []);
}
