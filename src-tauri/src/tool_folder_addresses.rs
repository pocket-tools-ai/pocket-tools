//! Where this app serves a tool's files: `tool://<folder>.localhost/<file
//! path>`, a folder for each tool's page, one for its icon, and one for each tool editor's draft and
//! render. How a folder's files are served is `tool_frame`'s, the same
//! wherever a tool is shown.
//!
//! Each folder is an origin of its own, which is what keeps a tool from the
//! app and from the other tools: see `docs/microphone.md`.

use std::fmt;

use tauri::http::{Response, Uri};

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

/// What a tool's id is split at: a label of a host holds 63 characters.
const LABEL_DIGITS: usize = 32;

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
            Folder::Tool(tool_id) => write!(f, "{}", labels_of(tool_id)),
            Folder::Icon(tool_id) => write!(f, "{}{ICON_SUFFIX}", labels_of(tool_id)),
            Folder::DraftOfEditor(editor_id) => write!(f, "{editor_id}{DRAFT_SUFFIX}"),
            Folder::RenderOfEditor(editor_id) => write!(f, "{editor_id}{RENDER_SUFFIX}"),
        }
    }
}

fn labels_of(tool_id: &NetworkId) -> String {
    let hex = tool_id.to_string();
    let (start, end) = hex.split_at(LABEL_DIGITS);
    format!("{start}.{end}")
}

fn tool_id_in(labels: &str) -> Option<NetworkId> {
    let (start, end) = labels.split_once('.')?;
    let is_whole = start.len() == LABEL_DIGITS;
    is_whole.then(|| format!("{start}{end}").parse().ok())?
}

impl Folder<'_> {
    // Android and Windows serve custom schemes as http://<scheme>.<host>.
    // There Tauri takes a page at `<scheme>.localhost` for the app's own, and
    // Android's webview gives every frame the means to call it: a tool must
    // never be served there.
    #[cfg(not(feature = "e2e-tests"))]
    pub fn url(&self) -> String {
        if cfg!(any(windows, target_os = "android")) {
            format!("http://{SCHEME}.{self}.localhost/")
        } else {
            format!("{SCHEME}://{self}.localhost/")
        }
    }

    // End-to-end builds serve tools from the app's own origin, under this
    // path, only because WebKitGTK's driver can't enter a frame of another
    // origin.
    #[cfg(feature = "e2e-tests")]
    pub fn url(&self) -> String {
        if cfg!(windows) {
            format!("http://tauri.localhost/__tools/{self}/")
        } else {
            format!("tauri://localhost/__tools/{self}/")
        }
    }
}

/// The name of the folder and the path in it that an address is of.
pub fn folder_and_path(uri: &Uri) -> Option<(&str, &str)> {
    let path = uri.path().trim_start_matches('/');
    if cfg!(feature = "e2e-tests") {
        return path.strip_prefix("__tools/")?.split_once('/');
    }
    // The webview gives those of Android and Windows as `tool://` too.
    Some((uri.host()?.strip_suffix(".localhost")?, path))
}

pub fn parse<'a>(folder: &'a str, file_path: &'a str) -> Option<(Folder<'a>, FolderRequest<'a>)> {
    let folder = if let Some(editor_id) = folder.strip_suffix(RENDER_SUFFIX) {
        Folder::RenderOfEditor(editor_id_in(editor_id)?)
    } else if let Some(editor_id) = folder.strip_suffix(DRAFT_SUFFIX) {
        Folder::DraftOfEditor(editor_id_in(editor_id)?)
    } else if let Some(tool_id) = folder.strip_suffix(ICON_SUFFIX) {
        Folder::Icon(tool_id_in(tool_id)?)
    } else {
        Folder::Tool(tool_id_in(folder)?)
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
    tool_frame::serve(&folder.url(), DRIVER_SCRIPTS, request, found)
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

    fn served(
        folder: Folder,
        path: &str,
        found: Option<&[u8]>,
        mime: Option<&str>,
    ) -> Response<Vec<u8>> {
        let request = FolderRequest::parse(path).expect("a path in a folder");
        let found = found.map(|bytes| ShownBlob {
            bytes: bytes.to_vec(),
            mime: mime.map(str::to_string),
        });
        serve(&folder, &request, found)
    }

    #[test]
    fn a_tool_may_load_from_its_own_folder_alone() {
        let tool_id = NetworkId::of(b"compra");
        let page = served(Folder::Tool(tool_id), "index.html", Some(b""), None);
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.starts_with(&format!("default-src {} ", Folder::Tool(tool_id).url())),
            "{policy}"
        );
        let draft = served(
            Folder::DraftOfEditor("some-editor"),
            "index.html",
            Some(b""),
            None,
        );
        let policy = draft.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.starts_with(&format!(
                "default-src {} ",
                Folder::DraftOfEditor("some-editor").url()
            )),
            "{policy}"
        );
    }

    #[test]
    fn each_folder_is_found_again_from_its_address() {
        let tool_id = NetworkId::of(b"compra");
        for folder in [
            Folder::Tool(tool_id),
            Folder::Icon(tool_id),
            Folder::DraftOfEditor("some-editor"),
            Folder::RenderOfEditor("some-editor"),
        ] {
            let asked = format!("{}lib/a.js", folder.url());
            let uri: Uri = asked.replace("http://tool.", "tool://").parse().unwrap();
            let (name, path) = folder_and_path(&uri).unwrap();
            let (found, request) = parse(name, path).unwrap();
            assert_eq!(found.to_string(), folder.to_string());
            assert_eq!(request, FolderRequest::File("lib/a.js"));
        }
    }

    #[cfg(not(feature = "e2e-tests"))]
    #[test]
    fn no_tool_is_served_where_the_app_is_or_another_tool_is() {
        let host = |folder: Folder| {
            folder
                .url()
                .parse::<Uri>()
                .unwrap()
                .host()
                .unwrap()
                .to_string()
        };
        let compra = host(Folder::Tool(NetworkId::of(b"compra")));
        for elsewhere in ["localhost", "tool.localhost", "tauri.localhost"] {
            assert_ne!(compra, elsewhere);
            assert!(
                folder_and_path(&format!("tool://{elsewhere}/index.html").parse().unwrap())
                    .and_then(|(folder, path)| parse(folder, path))
                    .is_none()
            );
        }
        assert_ne!(compra, host(Folder::Tool(NetworkId::of(b"menus"))));
        assert!(compra.split('.').all(|label| label.len() <= 63));
    }

    #[test]
    fn no_folder_name_can_write_into_the_policy() {
        assert!(parse("a;script-src *.draft", "index.html").is_none());
        assert!(parse("a b.render", "index.html").is_none());
        assert!(parse(".draft", "index.html").is_none());
        assert!(parse("..", "credentials.json").is_none());
    }

    #[test]
    fn a_rendered_page_gets_the_probe() {
        let page = served(
            Folder::RenderOfEditor("some-editor"),
            "index.html",
            Some(b"<h1>Hola</h1>"),
            None,
        );
        let probe = format!("<script>{RENDER_PROBE}</script>");
        assert!(page.body().starts_with(probe.as_bytes()));
        let draft = served(
            Folder::DraftOfEditor("some-editor"),
            "index.html",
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
