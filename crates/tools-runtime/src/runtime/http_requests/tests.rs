use std::collections::BTreeMap;

use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tool::{api::Base64, testing::TestTool};

use super::*;
use crate::{
    ToolsChange,
    personal_space::Permission,
    runtime::external_domains::ExternalDomainToDecide,
    testing::{Device, MemRelay, shopping_list},
};

fn domain(host: &str) -> ExternalDomain {
    host.parse().unwrap()
}

fn chords() -> ExternalDomain {
    domain("chords.example.net")
}

fn lyrics() -> ExternalDomain {
    domain("lyrics.example.org")
}

fn songbook() -> TestTool {
    shopping_list()
        .name("Cançoner")
        .external_domains(&["chords.example.net", "lyrics.example.org"])
}

fn get(url: &str) -> HttpRequest {
    HttpRequest {
        url: url.to_string(),
        method: "GET".to_string(),
        headers: Vec::new(),
        body: None,
    }
}

fn request_with_everything(method: &str, path: &str) -> HttpRequest {
    let headers = [
        ("content-type", "application/octet-stream"),
        ("authorization", "Bearer mine"),
        ("x-song", "42"),
    ];
    HttpRequest {
        url: format!("https://chords.example.net{path}"),
        method: method.to_string(),
        headers: headers
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .to_vec(),
        body: Some(Base64(vec![0, 159, 146, 150])),
    }
}

/// Stands for every domain. It answers with what it was asked, unless the path
/// says otherwise.
async fn start_internet() -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((connection, _)) = listener.accept().await {
            tokio::spawn(answer(connection));
        }
    });
    server
}

async fn answer(mut connection: TcpStream) {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(connection.read_u8().await.unwrap());
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head.trim_end().lines();
    let asked: Vec<&str> = lines.next().unwrap().split(' ').collect();
    let headers: BTreeMap<&str, &str> = lines.filter_map(|line| line.split_once(": ")).collect();
    let length = headers
        .get("content-length")
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];
    connection.read_exact(&mut body).await.unwrap();

    let redirect = |status: &str, to: &str| (status.to_string(), format!("location: {to}\r\n"));
    let (status, more_headers) = match asked[1] {
        "/see-other" => redirect("303 See Other", "https://lyrics.example.org/"),
        "/moved-for-now" => redirect("307 Temporary Redirect", "https://lyrics.example.org/"),
        "/stolen" => redirect("302 Found", "https://elsewhere.example.com/"),
        "/insecure" => redirect("302 Found", "http://lyrics.example.org/"),
        "/around" => redirect("302 Found", "/around"),
        "/missing" => (
            "404 Not Found".to_string(),
            "x-why: gone\r\nx-title: Cançó…\r\n".to_string(),
        ),
        _ => ("200 OK".to_string(), String::new()),
    };
    let answered = match asked[1] {
        "/" if headers["x-domain"] == "with-icon.example.net" => {
            b"<link rel=\"icon\" href=\"/icon.svg\">".to_vec()
        }
        "/icon.svg" => b"<svg/>".to_vec(),
        "/bytes" => body,
        "/heavy" => vec![b'a'; 10 * 1024 * 1024 + 1],
        _ => serde_json::json!({ "method": asked[0], "headers": headers, "body": Base64(body) })
            .to_string()
            .into_bytes(),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\n{more_headers}content-length: {}\r\nconnection: close\r\n\r\n",
        answered.len()
    );
    let _ = connection
        .write_all(&[head.as_bytes(), &answered].concat())
        .await;
}

async fn device_with_internet() -> Device {
    let mut marta = Device::new(&MemRelay::default()).await;
    marta.tools.http_request_sender.test_server = Some(start_internet().await);
    marta
}

async fn send(
    marta: &Device,
    tool_id: ToolId,
    request: HttpRequest,
) -> Result<HttpResponse, ExternalDomainError> {
    marta.tools.send_http_request(tool_id, request, &[]).await
}

async fn decide(
    marta: &Device,
    tool_id: ToolId,
    domains: &[ExternalDomain],
    permission: Permission,
) {
    for domain in domains {
        let deciding =
            marta
                .tools
                .set_external_domain_permission(tool_id, domain.clone(), permission);
        deciding.await.unwrap();
    }
}

async fn grant(marta: &Device, tool_id: ToolId, domains: &[ExternalDomain]) {
    decide(marta, tool_id, domains, Permission::Granted).await;
}

async fn why_refused(marta: &Device, tool_id: ToolId, request: HttpRequest) -> String {
    match send(marta, tool_id, request.clone()).await {
        Err(ExternalDomainError::Failed(why)) => why,
        other => panic!("{request:?} was not refused: {other:?}"),
    }
}

fn asked_of(response: &HttpResponse) -> Value {
    serde_json::from_slice(&response.body.0).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_waits_for_what_the_person_says_of_its_domain() {
    let marta = device_with_internet().await;
    let songs = marta.create(songbook()).await;
    let request = get("https://chords.example.net/song");
    let needed = ExternalDomainError::DecisionNeeded(ExternalDomainToDecide {
        tool_name: "Cançoner".to_string(),
        domain: chords(),
        purpose: "trobar cançons".to_string().try_into().unwrap(),
    });
    assert_eq!(
        send(&marta, songs, request.clone()).await,
        Err(needed.clone())
    );

    let for_now = [chords()];
    let sending = marta
        .tools
        .send_http_request(songs, request.clone(), &for_now);
    assert_eq!(sending.await.unwrap().status, 200);
    assert_eq!(send(&marta, songs, request.clone()).await, Err(needed));

    let before = marta.tools.snapshot();
    grant(&marta, songs, &[chords()]).await;
    decide(&marta, songs, &[lyrics()], Permission::Denied).await;
    assert_eq!(
        marta.tools.snapshot().changed_since(&before),
        [ToolsChange::Tool { tool_id: songs }]
    );
    assert_eq!(send(&marta, songs, request).await.unwrap().status, 200);
    // Even if it was let for now before they changed it.
    let for_now = [lyrics()];
    let sending =
        marta
            .tools
            .send_http_request(songs, get("https://lyrics.example.org/"), &for_now);
    let Err(ExternalDomainError::Failed(refused)) = sending.await else {
        panic!("it went where the person denied it");
    };
    assert!(refused.contains("does not let"));
    let about = marta.tools.tool_info(songs).await.unwrap();
    let permissions = about
        .external_domains
        .iter()
        .map(|listed| listed.permission);
    assert_eq!(
        permissions.collect::<Vec<_>>(),
        [Some(Permission::Granted), Some(Permission::Denied)]
    );

    marta.tools.uninstall(songs).await.unwrap();
    let personal = marta.tools.personal_space.contents();
    assert!(personal.borrow().external_domain_permissions.is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_version_is_asked_about_what_it_adds_and_loses_what_it_drops() {
    let marta = device_with_internet().await;
    let old = shopping_list().external_domains(&["chords.example.net"]);
    let songs = marta.create(old).await;
    grant(&marta, songs, &[chords()]).await;

    let new_version = shopping_list().external_domains(&["lyrics.example.org"]);
    let publishing = marta.tools.publish_new_version(songs, new_version.bundle());
    publishing.await.unwrap();

    let dropped = why_refused(&marta, songs, get("https://chords.example.net/")).await;
    assert!(dropped.contains("externalDomains"));
    let added = send(&marta, songs, get("https://lyrics.example.org/")).await;
    assert!(matches!(added, Err(ExternalDomainError::DecisionNeeded(_))));
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn any_method_headers_and_bytes_go_and_come_back_as_they_are() {
    let marta = device_with_internet().await;
    let songs = marta.create(songbook()).await;
    grant(&marta, songs, &[chords()]).await;

    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let sent = send(&marta, songs, request_with_everything(method, "/")).await;
        let asked = asked_of(&sent.unwrap());
        assert_eq!(asked["method"], method);
        assert_eq!(asked["headers"]["authorization"], "Bearer mine");
        assert_eq!(asked["headers"]["x-song"], "42");
        assert_eq!(asked["body"], "AJ+Slg==");
    }
    let echoed = send(&marta, songs, request_with_everything("POST", "/bytes")).await;
    assert_eq!(echoed.unwrap().body.0, [0, 159, 146, 150]);
    let missing = send(&marta, songs, get("https://chords.example.net/missing")).await;
    let missing = missing.unwrap();
    assert_eq!((missing.status, &*missing.status_text), (404, "Not Found"));
    let why = ("x-why".to_string(), "gone".to_string());
    assert!(missing.headers.contains(&why));
    let title = missing.headers.iter().find(|(name, _)| name == "x-title");
    let title: Vec<u8> = title
        .unwrap()
        .1
        .chars()
        .map(|c| u8::try_from(c).unwrap())
        .collect();
    assert_eq!(title, "Cançó…".as_bytes());
    let mut accented = get("https://chords.example.net/");
    accented.headers = vec![("x-title".to_string(), "Can\u{e7}\u{f3}".to_string())];
    assert_eq!(send(&marta, songs, accented).await.unwrap().status, 200);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_is_followed_as_a_browser_does_without_giving_secrets_away() {
    let marta = device_with_internet().await;
    let songs = marta.create(songbook()).await;
    grant(&marta, songs, &[chords(), lyrics()]).await;

    for (path, method, body) in [
        ("/see-other", "GET", ""),
        ("/moved-for-now", "POST", "AJ+Slg=="),
    ] {
        let sent = send(&marta, songs, request_with_everything("POST", path)).await;
        let response = sent.unwrap();
        assert_eq!(response.url, "https://lyrics.example.org/");
        let asked = asked_of(&response);
        assert_eq!(
            (&asked["method"], &asked["body"]),
            (&method.into(), &body.into())
        );
        assert_eq!(asked["headers"]["x-domain"], "lyrics.example.org");
        assert_eq!(asked["headers"].get("authorization"), None);
    }
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_led_to_an_undecided_domain_asks_about_it_unless_it_could_be_done_twice() {
    let marta = device_with_internet().await;
    let songs = marta.create(songbook()).await;
    grant(&marta, songs, &[chords()]).await;

    let led = get("https://chords.example.net/see-other");
    let Err(ExternalDomainError::DecisionNeeded(needed)) = send(&marta, songs, led.clone()).await
    else {
        panic!("it asks");
    };
    assert_eq!(needed.domain, lyrics());
    let once_let = marta
        .tools
        .send_http_request(songs, led.clone(), &[lyrics()])
        .await;
    assert_eq!(once_let.unwrap().url, "https://lyrics.example.org/");

    let post = request_with_everything("POST", "/see-other");
    let refused = why_refused(&marta, songs, post).await;
    assert!(refused.contains("has not let"), "{refused}");
    decide(&marta, songs, &[lyrics()], Permission::Denied).await;
    let refused = why_refused(&marta, songs, led).await;
    assert!(refused.contains("does not let"), "{refused}");
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_goes_nowhere_else_wherever_it_is_sent_or_led() {
    let marta = device_with_internet().await;
    let songs = marta.create(songbook()).await;
    grant(&marta, songs, &[chords(), lyrics()]).await;

    for (url, why) in [
        (
            "https://chords.example.net/stolen",
            "redirects to elsewhere.example.com",
        ),
        ("https://chords.example.net/insecure", "https://"),
        ("https://chords.example.net/around", "without end"),
        ("https://chords.example.net/heavy", "10 MB"),
        ("https://elsewhere.example.com/", "externalDomains"),
        ("http://chords.example.net/", "https://"),
        ("https://chords.example.net:8443/", "port"),
        ("https://me:pass@chords.example.net/", "user"),
        ("https://192.168.1.1/", "not a domain"),
        ("https://localhost/", "not a domain"),
        ("song", "not a URL"),
    ] {
        let refused = why_refused(&marta, songs, get(url)).await;
        assert!(refused.contains(why), "{url}: {refused}");
    }
    let mut elsewhere = get("https://chords.example.net/");
    elsewhere.headers = vec![("Host".to_string(), "elsewhere.example.com".to_string())];
    assert!(
        why_refused(&marta, songs, elsewhere)
            .await
            .contains("header")
    );
    let tunnel = HttpRequest {
        method: "CONNECT".to_string(),
        ..get("https://chords.example.net/")
    };
    assert!(why_refused(&marta, songs, tunnel).await.contains("method"));
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_is_asked_about_whatever_was_said_of_the_tool() {
    let marta = device_with_internet().await;
    let draft = songbook().bundle().manifest().unwrap();
    let request = get("https://chords.example.net/");
    let sending = marta
        .tools
        .send_http_request_of_draft(&draft, request.clone(), &[]);
    assert!(matches!(
        sending.await,
        Err(ExternalDomainError::DecisionNeeded(_))
    ));
    let for_now = [chords()];
    let sending = marta
        .tools
        .send_http_request_of_draft(&draft, request, &for_now);
    assert_eq!(sending.await.unwrap().status, 200);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_icon_of_a_domain_is_its_own_if_it_has_one() {
    let marta = device_with_internet().await;
    let icon = marta
        .tools
        .external_domain_icon(&domain("with-icon.example.net"))
        .await;
    assert_eq!(
        icon.unwrap().data_url(),
        "data:image/svg+xml;base64,PHN2Zy8+"
    );
    assert_eq!(marta.tools.external_domain_icon(&chords()).await, None);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_domain_that_is_not_there_says_why() {
    let mut marta = device_with_internet().await;
    let nobody_listens = TcpListener::bind("127.0.0.1:0").await.unwrap();
    marta.tools.http_request_sender.test_server = Some(nobody_listens.local_addr().unwrap());
    drop(nobody_listens);
    let songs = marta.create(songbook()).await;
    grant(&marta, songs, &[chords()]).await;
    let refused = why_refused(&marta, songs, get("https://chords.example.net/")).await;
    assert!(
        refused.starts_with("chords.example.net can't be reached now: ")
            && refused.contains("refused"),
        "{refused}"
    );
    marta.close().await;
}
