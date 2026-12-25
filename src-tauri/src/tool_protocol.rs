//! Where this app serves a tool's files: `tool://localhost/<folder>/<file
//! path>`, a folder for each tool's page, one for its icon, and one for each tool editor's draft and
//! render. How a folder's files are served is `tool_frame`'s, the same
//! wherever a tool is shown.

use std::fmt;

use tauri::http::Response;

use tool::NetworkId;
use tool_frame::FolderFile;
pub use tool_frame::{FolderRequest, status};
use tool_node::ShownBlob;

pub const SCHEME: &str = "tool";

/// After the id of a tool: the icon its manifest names, which is not its
/// page's to load.
const ICON_SUFFIX: &str = ".icon";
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
    Icon(NetworkId),
    DraftOfEditor(&'a str),
    RenderOfEditor(&'a str),
}

impl fmt::Display for Folder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Folder::Tool(tool_id) => write!(f, "{tool_id}"),
            Folder::Icon(tool_id) => write!(f, "{tool_id}{ICON_SUFFIX}"),
            Folder::DraftOfEditor(editor_id) => write!(f, "{editor_id}{DRAFT_SUFFIX}"),
            Folder::RenderOfEditor(editor_id) => write!(f, "{editor_id}{RENDER_SUFFIX}"),
        }
    }
}

pub fn parse(uri_path: &str) -> Option<(Folder<'_>, FolderRequest<'_>)> {
    let (folder, file_path) = uri_path.trim_start_matches('/').split_once('/')?;
    let folder = if let Some(editor_id) = folder.strip_suffix(RENDER_SUFFIX) {
        Folder::RenderOfEditor(editor_id_in(editor_id)?)
    } else if let Some(editor_id) = folder.strip_suffix(DRAFT_SUFFIX) {
        Folder::DraftOfEditor(editor_id_in(editor_id)?)
    } else if let Some(tool_id) = folder.strip_suffix(ICON_SUFFIX) {
        Folder::Icon(tool_id.parse().ok()?)
    } else {
        Folder::Tool(folder.parse().ok()?)
    };
    Some((folder, FolderRequest::parse(file_path)?))
}

// The folder's name goes into the policy, where nothing may end its source.
fn editor_id_in(name: &str) -> Option<&str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!name.is_empty() && name.chars().all(plain)).then_some(name)
}

/// The response to what was asked of `folder`, from `found`, what holds
/// the folder's files found for it: nothing for the tool API, which is the
/// same in every folder. Not found, and a tool may try again, when nothing
/// was.
pub fn serve(
    folder: &Folder,
    request: &FolderRequest,
    found: Option<ShownBlob>,
) -> Response<Vec<u8>> {
    let found = found.map(|ShownBlob { bytes, mime }| match (request, folder) {
        (FolderRequest::File(RENDERED_PAGE), Folder::RenderOfEditor(_)) => FolderFile {
            bytes: with_probe(&bytes),
            mime,
        },
        _ => FolderFile { bytes, mime },
    });
    let folder_url = format!("{FOLDERS_ROOT}/{folder}/");
    tool_frame::serve(&folder_url, DRIVER_SCRIPTS, request, found)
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
    use tauri::http::header;

    use super::*;

    fn served(uri_path: &str, found: Option<&[u8]>, mime: Option<&str>) -> Response<Vec<u8>> {
        let (folder, request) = parse(uri_path).expect("a tool's address");
        let found = found.map(|bytes| ShownBlob {
            bytes: bytes.to_vec(),
            mime: mime.map(str::to_string),
        });
        serve(&folder, &request, found)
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
