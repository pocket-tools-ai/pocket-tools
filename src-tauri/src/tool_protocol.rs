//! How a tool's files are served at `tool://localhost/<folder>/<file path>`,
//! whatever answers with them: this app from its tools and editors, or
//! anything else that holds a tool's files.

use std::fmt;

use tauri::http::{Response, StatusCode, header};

use tool::{BlobHash, NetworkId};
use tool_node::ShownBlob;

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
const FOLDERS_ROOT: &str = "http://tool.localhost";
#[cfg(all(not(any(windows, target_os = "android")), not(feature = "e2e-tests")))]
const FOLDERS_ROOT: &str = "tool://localhost";
// End-to-end builds serve tools from the app's own origin, under this path,
// only because WebKitGTK's driver can't enter a frame of another origin.
#[cfg(all(windows, feature = "e2e-tests"))]
const FOLDERS_ROOT: &str = "http://tauri.localhost/__tools";
#[cfg(all(not(windows), feature = "e2e-tests"))]
const FOLDERS_ROOT: &str = "tauri://localhost/__tools";

// Inside a frame the driver runs its scripts with the frame's own eval.
#[cfg(feature = "e2e-tests")]
const DRIVER_SCRIPTS: &str = " 'unsafe-eval'";
#[cfg(not(feature = "e2e-tests"))]
const DRIVER_SCRIPTS: &str = "";

pub enum Folder<'a> {
    Tool(NetworkId),
    DraftOfEditor(&'a str),
    RenderOfEditor(&'a str),
}

impl fmt::Display for Folder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Folder::Tool(tool_id) => write!(f, "{tool_id}"),
            Folder::DraftOfEditor(editor_id) => write!(f, "{editor_id}{DRAFT_SUFFIX}"),
            Folder::RenderOfEditor(editor_id) => write!(f, "{editor_id}{RENDER_SUFFIX}"),
        }
    }
}

pub enum Asked<'a> {
    ToolApi,
    Blob(BlobHash),
    File(&'a str),
}

pub fn parse(uri_path: &str) -> Option<(Folder<'_>, Asked<'_>)> {
    let (folder, file_path) = uri_path.trim_start_matches('/').split_once('/')?;
    let folder = if let Some(editor_id) = folder.strip_suffix(RENDER_SUFFIX) {
        Folder::RenderOfEditor(editor_id_in(editor_id)?)
    } else if let Some(editor_id) = folder.strip_suffix(DRAFT_SUFFIX) {
        Folder::DraftOfEditor(editor_id_in(editor_id)?)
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

// The folder's name goes into the policy, where nothing may end its source.
fn editor_id_in(name: &str) -> Option<&str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!name.is_empty() && name.chars().all(plain)).then_some(name)
}

/// A tool may load the files of its own folder and nothing else: no
/// network, no other tool.
fn content_security_policy(folder: &Folder) -> String {
    format!(
        "default-src {FOLDERS_ROOT}/{folder}/ data: blob: 'unsafe-inline'{DRIVER_SCRIPTS}; form-action 'none'"
    )
}

pub fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .body(Vec::new())
        .expect("a status and an empty body make a response")
}

/// What was said of the contents, or else what the path says of a file,
/// or else what the bytes look like.
fn content_type(asked: &Asked, contents: &ShownBlob) -> String {
    if let Some(said) = contents.mime.as_ref().filter(|said| !said.is_empty()) {
        return said.clone();
    }
    if let Asked::File(path) = asked {
        return mime_guess::from_path(path)
            .first_or_octet_stream()
            .to_string();
    }
    let bytes = &contents.bytes;
    if let Some(kind) = infer::get(bytes) {
        return kind.mime_type().to_string();
    }
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_lowercase();
    if start.contains("<svg") {
        return "image/svg+xml".to_string();
    }
    "application/octet-stream".to_string()
}

/// The response to what was asked of `folder`, from `found`, what holds the
/// folder's files found for it: nothing for the tool API, which is the same
/// in every folder. Not found, and a tool may try again, when nothing was.
pub fn serve(folder: &Folder, asked: &Asked, found: Option<ShownBlob>) -> Response<Vec<u8>> {
    let contents = match (asked, folder, found) {
        (Asked::ToolApi, _, _) => ShownBlob {
            bytes: TOOL_API.as_bytes().to_vec(),
            mime: Some("text/javascript".to_string()),
        },
        (Asked::File(RENDERED_PAGE), Folder::RenderOfEditor(_), Some(page)) => ShownBlob {
            bytes: with_probe(&page.bytes),
            ..page
        },
        (_, _, Some(found)) => found,
        (_, _, None) => return status(StatusCode::NOT_FOUND),
    };
    Response::builder()
        .header(header::CONTENT_TYPE, content_type(asked, &contents))
        // The sandboxed frame has no origin, so even its own files are
        // cross-origin to it, and its module scripts are fetched as such.
        // Its policy is what keeps it to its own folder.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            header::CONTENT_SECURITY_POLICY,
            content_security_policy(folder),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(contents.bytes)
        .expect("static headers and a body make a response")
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

#[cfg(test)]
mod tests {
    use super::*;

    fn served(uri_path: &str, found: Option<&[u8]>, mime: Option<&str>) -> Response<Vec<u8>> {
        let (folder, asked) = parse(uri_path).expect("a tool's address");
        let found = found.map(|bytes| ShownBlob {
            bytes: bytes.to_vec(),
            mime: mime.map(str::to_string),
        });
        serve(&folder, &asked, found)
    }

    #[test]
    fn a_file_is_served_with_the_type_its_path_says() {
        let tool_id = NetworkId::of(b"compra");
        let page = served(
            &format!("/{tool_id}/index.html"),
            Some(b"<h1>Hola</h1>"),
            None,
        );
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()[header::CONTENT_TYPE], "text/html");
        let missing = served(&format!("/{tool_id}/nope.js"), None, None);
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn a_tool_may_load_from_its_own_folder_alone() {
        let tool_id = NetworkId::of(b"compra");
        let page = served(&format!("/{tool_id}/index.html"), Some(b""), None);
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.starts_with(&format!("default-src {FOLDERS_ROOT}/{tool_id}/ ")),
            "{policy}"
        );
        let draft = served("/some-editor.draft/index.html", Some(b""), None);
        let policy = draft.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.starts_with(&format!("default-src {FOLDERS_ROOT}/some-editor.draft/ ")),
            "{policy}"
        );
    }

    #[test]
    fn no_folder_name_can_write_into_the_policy() {
        assert!(parse("/a;script-src *.draft/index.html").is_none());
        assert!(parse("/a b.render/index.html").is_none());
        assert!(parse("/.draft/index.html").is_none());
        assert!(parse("/../credentials.json").is_none());
    }

    #[test]
    fn the_tool_api_is_in_every_folder() {
        let api = served("/some-editor.render/__api.js", None, None);
        assert_eq!(api.status(), StatusCode::OK);
        assert_eq!(api.body().as_slice(), TOOL_API.as_bytes());
    }

    #[test]
    fn a_blob_has_the_type_it_was_stored_as_or_looks_like() {
        let tool_id = NetworkId::of(b"compra");
        let blob = |hash: &str| format!("/{tool_id}/__blobs/{hash}");
        let hash = BlobHash::of(b"a picture").to_string();
        let said = served(&blob(&hash), Some(b"a picture"), Some("image/png"));
        assert_eq!(said.headers()[header::CONTENT_TYPE], "image/png");
        let sniffed = served(&blob(&hash), Some(b"<svg/>"), Some(""));
        assert_eq!(sniffed.headers()[header::CONTENT_TYPE], "image/svg+xml");
        assert!(parse(&blob("nope")).is_none());
    }

    #[test]
    fn a_rendered_page_gets_the_probe() {
        let page = served(
            "/some-editor.render/index.html",
            Some(b"<h1>Hola</h1>"),
            None,
        );
        let probe = format!("<script>{RENDER_PROBE}</script>");
        assert!(page.body().starts_with(probe.as_bytes()));
        let draft = served(
            "/some-editor.draft/index.html",
            Some(b"<h1>Hola</h1>"),
            None,
        );
        assert_eq!(draft.body().as_slice(), b"<h1>Hola</h1>");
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
}
