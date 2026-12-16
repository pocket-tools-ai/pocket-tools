use tauri::http::{Response, StatusCode, header};

use tool::{BlobHash, NetworkId};
use tool_node::ShownBlob;

use crate::{editors::Editors, tools::Tools};

pub const SCHEME: &str = "tool";

/// Every tool finds the tool API at this path inside its own folder.
const TOOL_API_PATH: &str = "__api.js";
const TOOL_API: &str = include_str!("../../toolkit/api.js");
/// A tool shows a blob through its own folder, since it can load nothing else.
const TOOL_BLOBS_PREFIX: &str = "__blobs/";
/// After the id of a tool editor, where a tool's id would be: the files of
/// its draft.
const DRAFT_SUFFIX: &str = ".draft";
/// After the id of a tool editor: the files its check renders, which may be
/// mid-change and other than the draft on show.
const RENDER_SUFFIX: &str = ".render";
/// Runs first in the page a check renders, to tell the app what it found.
const RENDER_PROBE: &str = include_str!("../../toolkit/render-probe.js");
const RENDERED_PAGE: &str = "index.html";

// Android and Windows serve custom schemes as http://<scheme>.localhost.
#[cfg(all(any(windows, target_os = "android"), not(feature = "e2e-tests")))]
const OWN_FILES: &str = "http://tool.localhost";
#[cfg(all(not(any(windows, target_os = "android")), not(feature = "e2e-tests")))]
const OWN_FILES: &str = "tool:";
#[cfg(all(windows, feature = "e2e-tests"))]
const OWN_FILES: &str = "http://tauri.localhost";
#[cfg(all(not(windows), feature = "e2e-tests"))]
const OWN_FILES: &str = "tauri:";

// End-to-end builds serve tools from the app's own origin, under this path,
// only because WebKitGTK's driver can't enter a frame of another origin.
#[cfg(feature = "e2e-tests")]
const IN_APP_ORIGIN: &str = "/__tools";
// Inside a frame the driver runs its scripts with the frame's own eval.
#[cfg(feature = "e2e-tests")]
const DRIVER_SCRIPTS: &str = " 'unsafe-eval'";
#[cfg(not(feature = "e2e-tests"))]
const DRIVER_SCRIPTS: &str = "";

enum Folder<'a> {
    Tool(NetworkId),
    DraftOfEditor(&'a str),
    RenderOfEditor(&'a str),
}

enum Asked<'a> {
    ToolApi,
    Blob(BlobHash),
    File(&'a str),
}

fn parse(uri_path: &str) -> Option<(Folder<'_>, Asked<'_>)> {
    let (folder, file_path) = uri_path.trim_start_matches('/').split_once('/')?;
    let folder = if let Some(editor_id) = folder.strip_suffix(RENDER_SUFFIX) {
        Folder::RenderOfEditor(editor_id)
    } else if let Some(editor_id) = folder.strip_suffix(DRAFT_SUFFIX) {
        Folder::DraftOfEditor(editor_id)
    } else {
        Folder::Tool(folder.parse().ok()?)
    };
    let asked = if file_path == TOOL_API_PATH {
        Asked::ToolApi
    } else if let Some(hash) = file_path.strip_prefix(TOOL_BLOBS_PREFIX) {
        Asked::Blob(hash.parse().ok()?)
    } else {
        Asked::File(file_path)
    };
    Some((folder, asked))
}

/// A tool may load its own files and nothing else: no network, no other tool.
fn content_security_policy() -> String {
    format!(
        "default-src {OWN_FILES} data: blob: 'unsafe-inline'{DRIVER_SCRIPTS}; form-action 'none'"
    )
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .body(Vec::new())
        .expect("a status and an empty body make a response")
}

fn response(content_type: &str, contents: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        // The sandboxed frame has no origin, so even its own files are
        // cross-origin to it.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_SECURITY_POLICY, content_security_policy())
        .header(header::CACHE_CONTROL, "no-store")
        .body(contents)
        .expect("static headers and a body make a response")
}

fn file_response(path: &str, contents: Vec<u8>) -> Response<Vec<u8>> {
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    response(content_type.as_ref(), contents)
}

/// What the tool said the blob is, or else what its bytes look like.
fn blob_type(bytes: &[u8], said: Option<String>) -> String {
    if let Some(said) = said.filter(|said| !said.is_empty()) {
        return said;
    }
    if let Some(kind) = infer::get(bytes) {
        return kind.mime_type().to_string();
    }
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_lowercase();
    if start.contains("<svg") {
        return "image/svg+xml".to_string();
    }
    "application/octet-stream".to_string()
}

fn blob_response(shown: Option<ShownBlob>) -> Response<Vec<u8>> {
    match shown {
        Some(ShownBlob { bytes, mime }) => response(&blob_type(&bytes, mime), bytes),
        // Not on this device yet: the tool may try again.
        None => status(StatusCode::NOT_FOUND),
    }
}

/// Puts the probe in a page before anything of the tool's: after the start
/// of its `<head>`, or else of its `<html>`, or else after its doctype, so
/// the page does not fall into quirks mode.
fn with_probe(page: &[u8]) -> Vec<u8> {
    fn after_tag(lowercase: &str, name: &str) -> Option<usize> {
        let mut from = 0;
        while let Some(found) = lowercase[from..].find(name) {
            let start = from + found;
            let next = lowercase[start + name.len()..].chars().next();
            if matches!(next, Some(c) if c == '>' || c.is_ascii_whitespace()) {
                return Some(start + lowercase[start..].find('>')? + 1);
            }
            from = start + name.len();
        }
        None
    }
    let page = String::from_utf8_lossy(page);
    let lowercase = page.to_ascii_lowercase();
    let at = after_tag(&lowercase, "<head")
        .or_else(|| after_tag(&lowercase, "<html"))
        .or_else(|| after_tag(&lowercase, "<!doctype"))
        .unwrap_or(0);
    format!(
        "{}<script>{RENDER_PROBE}</script>{}",
        &page[..at],
        &page[at..]
    )
    .into_bytes()
}

/// Answers `tool://localhost/<tool id>/<file path>` from the tool's files,
/// `tool://localhost/<editor id>.draft/<file path>` from the draft of a
/// tool editor, and `tool://localhost/<editor id>.render/<file path>` from
/// what its check renders.
pub async fn respond(tools: &Tools, editors: &Editors, uri_path: &str) -> Response<Vec<u8>> {
    let Some((folder, asked)) = parse(uri_path) else {
        return status(StatusCode::NOT_FOUND);
    };
    let (file_path, contents) = match (asked, folder) {
        (Asked::ToolApi, _) => (TOOL_API_PATH, Some(TOOL_API.as_bytes().to_vec())),
        (Asked::Blob(hash), Folder::Tool(tool_id)) => {
            return blob_response(tools.tool_blob(tool_id, &hash).await);
        }
        (
            Asked::Blob(hash),
            Folder::DraftOfEditor(editor_id) | Folder::RenderOfEditor(editor_id),
        ) => {
            let shown = match editors.draft_blob(editor_id, &hash).await {
                Some(shown) => Some(shown),
                // What the copy of the tool's data names.
                None => tools
                    .device_blob(&hash)
                    .await
                    .map(|bytes| ShownBlob { bytes, mime: None }),
            };
            return blob_response(shown);
        }
        (Asked::File(path), Folder::Tool(tool_id)) => (path, tools.tool_file(tool_id, path).await),
        (Asked::File(path), Folder::DraftOfEditor(editor_id)) => {
            (path, editors.draft_file(editor_id, path))
        }
        (Asked::File(path), Folder::RenderOfEditor(editor_id)) => {
            let rendered = editors.rendered_file(editor_id, path);
            (
                path,
                rendered.map(|contents| match path {
                    RENDERED_PAGE => with_probe(&contents),
                    _ => contents,
                }),
            )
        }
    };
    match contents {
        Some(contents) => file_response(file_path, contents),
        None => status(StatusCode::NOT_FOUND),
    }
}

#[cfg(feature = "e2e-tests")]
pub async fn respond_in_app_origin(app: &tauri::AppHandle, uri_path: &str) -> Response<Vec<u8>> {
    use tauri::Manager;
    if let Some(tool_path) = uri_path.strip_prefix(IN_APP_ORIGIN) {
        return respond(&app.state::<Tools>(), &app.state::<Editors>(), tool_path).await;
    }
    // Taking over the app's scheme takes over Tauri's serving of its files.
    let Some(asset) = app.asset_resolver().get(uri_path.to_string()) else {
        return status(StatusCode::NOT_FOUND);
    };
    let mut response = Response::builder().header(header::CONTENT_TYPE, asset.mime_type);
    if let Some(csp) = asset.csp_header {
        response = response.header(header::CONTENT_SECURITY_POLICY, csp);
    }
    response
        .body(asset.bytes)
        .expect("an asset's headers and bytes make a response")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::test_device::{Device, MemRelay, shopping_list};

    async fn with_tool() -> (Device, NetworkId) {
        let device = Device::new(&MemRelay::default()).await;
        let compra = device.create(shopping_list("Compra")).await;
        (device, compra)
    }

    async fn respond(device: &Device, uri_path: &str) -> Response<Vec<u8>> {
        super::respond(&device.tools, &Editors::new(None), uri_path).await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serves_a_tools_own_files_with_their_type() {
        let (device, compra) = with_tool().await;
        let response = respond(&device, &format!("/{compra}/index.html")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html");
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );

        let nested = respond(&device, &format!("/{compra}/topics/items/topic.json")).await;
        assert_eq!(nested.status(), StatusCode::OK);
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serves_the_tool_api_inside_every_tool() {
        let (device, compra) = with_tool().await;
        let response = respond(&device, &format!("/{compra}/__api.js")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.body().as_slice(), TOOL_API.as_bytes());
        device.close().await;
    }

    #[test]
    fn the_probe_goes_before_anything_of_the_tools() {
        let probed = |page: &str| String::from_utf8(with_probe(page.as_bytes())).unwrap();
        let probe = format!("<script>{RENDER_PROBE}</script>");

        let page = probed(
            "<!DOCTYPE html>\n<HTML lang=\"ca\"><Head>\n<script type=\"module\" src=\"app.js\"></script></head><body><header>x</header></body></HTML>",
        );
        assert!(page.starts_with(&format!(
            "<!DOCTYPE html>\n<HTML lang=\"ca\"><Head>{probe}\n<script"
        )));

        let page = probed("<!doctype html><html><header>x</header><body></body></html>");
        assert!(page.starts_with(&format!("<!doctype html><html>{probe}<header>")));

        assert!(
            probed("<!doctype html><h1>Hola</h1>")
                .starts_with(&format!("<!doctype html>{probe}<h1>"))
        );
        assert_eq!(probed("<h1>Hola</h1>"), format!("{probe}<h1>Hola</h1>"));
    }

    #[test]
    fn the_probe_never_ends_its_own_script() {
        assert!(!RENDER_PROBE.to_ascii_lowercase().contains("</script"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn what_no_check_renders_is_not_found() {
        let (device, _) = with_tool().await;
        let response = respond(&device, "/some-editor.render/index.html").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        // The tool API and Framework7 are there as in any tool.
        let api = respond(&device, "/some-editor.render/__api.js").await;
        assert_eq!(api.status(), StatusCode::OK);
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_missing_file_or_tool_is_not_found() {
        let (device, compra) = with_tool().await;
        let response = respond(&device, &format!("/{compra}/nope.js")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let no_tool = respond(&device, "/../credentials.json").await;
        assert_eq!(no_tool.status(), StatusCode::NOT_FOUND);
        let not_installed = NetworkId::of(b"some other tool");
        let no_tool = respond(&device, &format!("/{not_installed}/index.html")).await;
        assert_eq!(no_tool.status(), StatusCode::NOT_FOUND);
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serves_blobs_inside_every_tool_with_the_type_they_were_stored_as() {
        let (device, compra) = with_tool().await;
        // A tool shows blobs while it is open.
        let node = device.tools.open(compra).await.unwrap();
        let picture = node
            .store_blob(b"a picture".to_vec(), "image/png", None)
            .await;
        let picture = picture.unwrap();
        // Stored without saying what it is.
        let drawing = node.store_blob(b"<svg/>".to_vec(), "", None).await.unwrap();
        let served =
            async |hash: String| respond(&device, &format!("/{compra}/__blobs/{hash}")).await;

        let shown = served(picture.to_string()).await;
        assert_eq!(shown.body().as_slice(), b"a picture");
        assert_eq!(shown.headers()[header::CONTENT_TYPE], "image/png");
        let sniffed = served(drawing.to_string()).await;
        assert_eq!(sniffed.headers()[header::CONTENT_TYPE], "image/svg+xml");

        // Not here yet, or never: the tool may try again.
        let missing = served(BlobHash::of(b"elsewhere").to_string()).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let nonsense = served("nope".to_string()).await;
        assert_eq!(nonsense.status(), StatusCode::NOT_FOUND);
        device.close().await;
    }
}
