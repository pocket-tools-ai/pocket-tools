use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tool::testing::TestTool;

use super::*;
use crate::{
    ToolsChange,
    testing::{Device, MemRelay, shopping_list},
};

const SONG: &str = "https://acordes.example.net/song";

fn site(host: &str) -> Site {
    host.parse().unwrap()
}

fn songbook() -> TestTool {
    shopping_list()
        .name("Cançoner")
        .sites(&["acordes.example.net", "lletres.example.org"])
}

fn answer(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status}\r\n{headers}content-length: {length}\r\nconnection: close\r\n\r\n"
    );
    [head.as_bytes(), body].concat()
}

/// Every site at once: what it answers depends on the site and the path.
async fn start_sites() -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut connection, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut asked = Vec::new();
                while !asked.ends_with(b"\r\n\r\n") {
                    asked.push(connection.read_u8().await.unwrap());
                }
                let asked = String::from_utf8(asked).unwrap();
                let path = asked.split(' ').nth(1).unwrap();
                let (_, site) = asked.split_once("x-site: ").unwrap();
                let site = site.lines().next().unwrap();
                let answered = match path {
                    "/song" => answer(
                        "200 OK",
                        "content-type: text/plain; charset=iso-8859-1\r\n",
                        b"can\xe7\xf3",
                    ),
                    "/page" => answer(
                        "200 OK",
                        "content-type: text/html\r\n",
                        b"<meta charset=\"windows-1252\">can\xe7\xf3",
                    ),
                    "/moved" => answer(
                        "302 Found",
                        "location: https://lletres.example.org/where\r\n",
                        b"",
                    ),
                    "/stolen" => answer(
                        "302 Found",
                        "location: https://elsewhere.example.com/where\r\n",
                        b"",
                    ),
                    "/insecure" => answer(
                        "302 Found",
                        "location: http://lletres.example.org/where\r\n",
                        b"",
                    ),
                    "/around" => answer("302 Found", "location: /around\r\n", b""),
                    "/where" => answer("200 OK", "", site.as_bytes()),
                    "/heavy" => answer("200 OK", "", &vec![b'a'; 5 * 1024 * 1024 + 1]),
                    _ => answer("404 Not Found", "", b"no such song"),
                };
                let _ = connection.write_all(&answered).await;
            });
        }
    });
    server
}

async fn device_with_sites() -> Device {
    let mut marta = Device::new(&MemRelay::default()).await;
    marta.tools.site_fetcher.test_server = Some(start_sites().await);
    marta
}

async fn fetch(
    marta: &Device,
    tool_id: ToolId,
    url: &str,
    allowed_for_now: &[Site],
) -> Result<FetchedText, CallToSitesError> {
    let call = CallToSites::FetchText {
        url: url.to_string(),
    };
    let calling = marta.tools.call_to_sites(tool_id, call, allowed_for_now);
    calling.await
}

async fn why_refused(marta: &Device, tool_id: ToolId, url: &str) -> String {
    match fetch(marta, tool_id, url, &[]).await {
        Err(CallToSitesError::Failed(why)) => why,
        other => panic!("{url} was not refused: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_person_is_asked_once_about_all_the_sites_a_tool_lists() {
    let marta = device_with_sites().await;
    let songs = marta.create(songbook()).await;
    let sites = vec![site("acordes.example.net"), site("lletres.example.org")];
    let asked = CallToSitesError::DecisionNeeded(SitesToDecide {
        tool_name: "Cançoner".to_string(),
        sites: sites.clone(),
    });
    assert_eq!(fetch(&marta, songs, SONG, &[]).await, Err(asked.clone()));

    let allowed_for_now = fetch(&marta, songs, SONG, &sites).await.unwrap();
    assert_eq!(allowed_for_now.text, "cançó");
    assert_eq!(fetch(&marta, songs, SONG, &[]).await, Err(asked));

    let before = marta.tools.snapshot();
    let granting = marta
        .tools
        .set_sites_permission(songs, sites.clone(), Permission::Granted);
    granting.await.unwrap();
    assert_eq!(
        marta.tools.snapshot().changed_since(&before),
        [ToolsChange::Tool { tool_id: songs }]
    );
    assert_eq!(fetch(&marta, songs, SONG, &[]).await.unwrap().text, "cançó");

    let denying = marta
        .tools
        .set_sites_permission(songs, sites[..1].to_vec(), Permission::Denied);
    denying.await.unwrap();
    assert!(
        why_refused(&marta, songs, SONG)
            .await
            .contains("does not let")
    );
    let about = marta.tools.tool_info(songs).await.unwrap();
    let permissions: Vec<_> = about.sites.iter().map(|site| site.permission).collect();
    assert_eq!(
        permissions,
        [Some(Permission::Denied), Some(Permission::Granted)]
    );

    marta.tools.uninstall(songs).await.unwrap();
    let personal = marta.tools.personal_space.contents();
    assert!(personal.borrow().site_permissions.is_empty());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_site_a_new_version_adds_is_asked_about_and_one_it_drops_is_out_of_reach() {
    let marta = device_with_sites().await;
    let songs = marta
        .create(shopping_list().sites(&["acordes.example.net"]))
        .await;
    let old = site("acordes.example.net");
    let granting = marta
        .tools
        .set_sites_permission(songs, vec![old], Permission::Granted);
    granting.await.unwrap();

    let new_version = shopping_list().sites(&["lletres.example.org"]).bundle();
    let publishing = marta.tools.publish_new_version(songs, new_version);
    publishing.await.unwrap();

    assert!(why_refused(&marta, songs, SONG).await.contains("manifest"));
    let added = fetch(&marta, songs, "https://lletres.example.org/where", &[]).await;
    let Err(CallToSitesError::DecisionNeeded(asked)) = added else {
        panic!("nobody let it read from there: {added:?}");
    };
    assert_eq!(asked.sites, [site("lletres.example.org")]);
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_reads_only_from_the_sites_it_was_let_wherever_they_lead() {
    let marta = device_with_sites().await;
    let songs = marta.create(songbook()).await;
    let sites = vec![site("acordes.example.net"), site("lletres.example.org")];
    let granting = marta
        .tools
        .set_sites_permission(songs, sites, Permission::Granted);
    granting.await.unwrap();
    let at = |path: &str| format!("https://acordes.example.net{path}");

    let moved = fetch(&marta, songs, &at("/moved"), &[]).await.unwrap();
    assert_eq!(moved.text, "lletres.example.org");
    assert_eq!(moved.url, "https://lletres.example.org/where");
    let page = fetch(&marta, songs, &at("/page"), &[]).await.unwrap();
    assert!(page.text.ends_with("cançó"));
    let missing = fetch(&marta, songs, &at("/nope"), &[]).await.unwrap();
    assert_eq!((missing.status, &*missing.text), (404, "no such song"));

    for (address, why) in [
        (at("/stolen"), "leads to elsewhere.example.com"),
        (at("/insecure"), "https://"),
        (at("/around"), "without end"),
        (at("/heavy"), "5 MB"),
        ("https://elsewhere.example.com/".to_string(), "manifest"),
        ("http://acordes.example.net/song".to_string(), "https://"),
        ("https://acordes.example.net:8443/".to_string(), "port"),
        ("https://me:pass@acordes.example.net/".to_string(), "user"),
        ("https://192.168.1.1/".to_string(), "not a site"),
        ("https://localhost/".to_string(), "not a site"),
        ("song".to_string(), "not an address"),
    ] {
        let refused = why_refused(&marta, songs, &address).await;
        assert!(refused.contains(why), "{address}: {refused}");
    }
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_is_asked_about_whatever_was_said_of_the_tool() {
    let marta = device_with_sites().await;
    let draft = songbook().bundle().manifest().unwrap();
    let call = CallToSites::FetchText {
        url: SONG.to_string(),
    };
    let asked = marta
        .tools
        .call_to_sites_of_draft(&draft, call.clone(), &[])
        .await;
    assert!(matches!(asked, Err(CallToSitesError::DecisionNeeded(_))));
    let fetched = marta
        .tools
        .call_to_sites_of_draft(&draft, call, &draft.sites)
        .await;
    assert_eq!(fetched.unwrap().text, "cançó");
    marta.close().await;
}
