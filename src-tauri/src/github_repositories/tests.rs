use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::*;

const COMMIT: &str = "c0ffee";
const TAGGED_COMMIT: &str = "7a9";

async fn github_with(files: &[(&str, &str)]) -> (GithubRepositories, Arc<AtomicUsize>) {
    let tree: Vec<_> = files
        .iter()
        .map(|(path, contents)| {
            serde_json::json!({ "path": path, "mode": "100644", "size": contents.len() })
        })
        .chain([
            serde_json::json!({ "path": "list/ui", "mode": "040000" }),
            serde_json::json!({ "path": "list/passwords", "mode": "120000", "size": 11 }),
        ])
        .collect();
    let mut answers = HashMap::from([
        (
            "/repos/someone/tools/commits/HEAD".to_string(),
            COMMIT.to_string(),
        ),
        (
            format!("/repos/someone/tools/git/trees/{COMMIT}?recursive=1"),
            serde_json::json!({ "tree": tree, "truncated": false }).to_string(),
        ),
        (
            "/repos/someone/tools/commits/v1.0".to_string(),
            TAGGED_COMMIT.to_string(),
        ),
        (
            format!("/repos/someone/tools/git/trees/{TAGGED_COMMIT}?recursive=1"),
            serde_json::json!({
                "tree": [{ "path": "index.json", "mode": "100644", "size": 9 }],
                "truncated": false,
            })
            .to_string(),
        ),
        (
            format!("/someone/tools/{TAGGED_COMMIT}/index.json"),
            "{\"v\": 1}".to_string(),
        ),
    ]);
    for (path, contents) in files {
        answers.insert(
            format!("/someone/tools/{COMMIT}/{path}"),
            contents.to_string(),
        );
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let times_looked = Arc::new(AtomicUsize::new(0));
    let counted = times_looked.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = vec![0; 4096];
            let read = socket.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..read]).to_string();
            let path = request.split(' ').nth(1).unwrap_or_default();
            if path.ends_with("commits/HEAD") {
                counted.fetch_add(1, Ordering::SeqCst);
            }
            let (status, body) = match answers.get(path) {
                Some(body) => ("200 OK", body.as_str()),
                None if path.starts_with("/repos/someone/tools/commits/") => {
                    ("422 Unprocessable Entity", "")
                }
                None => ("404 Not Found", ""),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(format!("{head}{body}").as_bytes()).await;
        }
    });
    (GithubRepositories::at(url.clone(), url), times_looked)
}

const FILES: &[(&str, &str)] = &[
    ("index.json", "{}"),
    ("list/README.md", "Add things"),
    ("list/ui/app.js", "app"),
    ("list/ui/lib/big.js", "library"),
    ("list/ui2/app.js", "other"),
    ("listed/README.md", "Another"),
];
const TOOLS: &str = "someone/tools";

#[tokio::test]
async fn a_repository_or_one_of_its_folders_is_listed() {
    let (github, _) = github_with(FILES).await;

    let all = github.list(TOOLS, None).await.unwrap();
    assert!(all.contains("- list/ui/app.js (3 bytes)"), "{all}");
    assert!(!all.contains("passwords"), "a link is no file: {all}");

    assert_eq!(
        github.list(TOOLS, Some("list/ui/")).await.unwrap(),
        "- app.js (3 bytes)\n- lib/big.js (7 bytes)"
    );
    let missing = github.list(TOOLS, Some("lis")).await;
    assert!(matches!(missing, Err(RepositoryError::NoSuchFile { .. })));
}

#[tokio::test]
async fn a_large_repository_is_listed_a_folder_at_a_time() {
    let paths: Vec<String> = (0..300).map(|n| format!("src/{n}.js")).collect();
    let mut files: Vec<(&str, &str)> = paths.iter().map(|path| (path.as_str(), "x")).collect();
    files.push(("README.md", "Read me"));
    let (github, _) = github_with(&files).await;

    let listed = github.list(TOOLS, None).await.unwrap();

    assert!(
        listed.starts_with("- README.md (7 bytes)\n- src/ (300 files)\n"),
        "{listed}"
    );
    assert!(listed.contains("`folder`"));
}

#[tokio::test]
async fn a_file_is_read_from_the_commit_that_was_listed() {
    let (github, times_looked) = github_with(FILES).await;
    github.list(TOOLS, None).await.unwrap();

    let read = github.read(TOOLS, "list/README.md").await.unwrap();

    assert_eq!(read, "Add things");
    assert_eq!(times_looked.load(Ordering::SeqCst), 1);
    for path in ["nope.md", "list", "list/../index.json"] {
        let refused = github.read(TOOLS, path).await;
        assert!(
            matches!(refused, Err(RepositoryError::NoSuchFile { .. })),
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_whole_folder_or_only_parts_of_it_can_be_had() {
    let (github, _) = github_with(FILES).await;

    let whole = github.files(TOOLS, "list", None).await.unwrap();
    assert_eq!(
        whole.keys().collect::<Vec<_>>(),
        ["README.md", "ui/app.js", "ui/lib/big.js", "ui2/app.js"]
    );

    let folder = ["ui/".to_string()];
    let parts = github.files(TOOLS, "list", Some(&folder)).await.unwrap();
    assert_eq!(
        parts.keys().collect::<Vec<_>>(),
        ["ui/app.js", "ui/lib/big.js"]
    );
    assert_eq!(parts["ui/app.js"], b"app");

    let missing = ["ui".to_string(), "rules".to_string()];
    let refused = github.files(TOOLS, "list", Some(&missing)).await;
    assert!(
        matches!(refused, Err(RepositoryError::NoSuchFile { path, .. }) if path == "list/rules")
    );

    let all = github.files(TOOLS, "", None).await.unwrap();
    assert_eq!(all["listed/README.md"], b"Another");
}

#[tokio::test]
async fn what_is_not_a_public_repository_is_refused() {
    let (github, _) = github_with(FILES).await;

    let missing = github.list("someone/private", None).await;
    assert!(matches!(missing, Err(RepositoryError::NoSuchRepository(_))));
    for text in [
        "",
        "tools",
        "a/b/c",
        "https://example.com/a/b",
        "../b",
        "a/..",
        "a/b@",
        "a/b@../main",
        "a/b@v1/x",
    ] {
        assert!(Repository::parse(text).is_err(), "{text}");
    }
    assert_eq!(
        Repository::parse("https://github.com/someone/tools.git").unwrap(),
        Repository::parse("someone/tools").unwrap()
    );
}

#[tokio::test]
async fn a_repository_is_read_at_the_tag_it_names() {
    let (github, _) = github_with(FILES).await;

    let tagged = github.list("someone/tools@v1.0", None).await.unwrap();
    assert_eq!(tagged, "- index.json (9 bytes)");
    let read = github.read("someone/tools@v1.0", "index.json").await;
    assert_eq!(read.unwrap(), "{\"v\": 1}");
    let newest = github.read(TOOLS, "index.json").await;
    assert_eq!(newest.unwrap(), "{}");

    let missing = github.list("someone/tools@v9.9", None).await;
    assert!(matches!(missing, Err(RepositoryError::NothingAt(_))));
}

/// Run by hand, with `--ignored`: it needs the network, and the app's version tagged.
#[tokio::test]
#[ignore]
async fn every_example_the_instructions_name_makes_a_tool() {
    const EXAMPLES: &str = tool_editor::EXAMPLES_REPOSITORY;
    assert!(tool_editor::INSTRUCTIONS.contains(EXAMPLES));
    let github = GithubRepositories::default();
    println!("{}", github.list(EXAMPLES, Some("examples")).await.unwrap());
    let index = github.read(EXAMPLES, "examples/index.json").await.unwrap();
    let index: serde_json::Value = serde_json::from_str(&index).unwrap();
    for example in index["examples"].as_array().unwrap() {
        let name = example["folder"].as_str().unwrap();
        let folder = format!("examples/{name}");
        let files = github.files(EXAMPLES, &folder, None).await.unwrap();
        let files = tool::ToolBundle::new(files).unwrap();
        let checked = tool_fuzzer::report::check(files.made_by_fictional_author("me"), 1);
        assert!(checked.valid(), "{name}: {:?}", checked.problems);
        println!("{name} makes a tool");
    }
}

#[tokio::test]
async fn while_github_answers_nothing_a_repository_is_listed_as_it_was() {
    let (mut github, _) = github_with(FILES).await;
    let listed = github.list(TOOLS, None).await.unwrap();

    github.api = Url::parse("http://127.0.0.1:1").unwrap();
    assert_eq!(github.list(TOOLS, None).await.unwrap(), listed);
    let never_seen = github.list("someone/else", None).await;
    assert!(matches!(never_seen, Err(RepositoryError::NotReached(_))));
}

#[tokio::test]
async fn what_stands_for_a_file_kept_elsewhere_is_not_taken_for_it() {
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:c0ffee\nsize 9057341\n";
    let (github, _) = github_with(&[("two.wasm", pointer)]).await;

    let copied = github.files(TOOLS, "", None).await;
    assert!(matches!(copied, Err(RepositoryError::KeptInLfs(_))));
}
