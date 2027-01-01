//! Each folder is an origin of its own, which is what keeps a tool from the app and from the
//! other tools: see `docs/microphone.md`.

use std::fmt;

use tauri::http::{Response, Uri};

use tool::{PreferredLanguages, ToolId};
use tool_frame::FolderFile;
pub use tool_frame::{FolderRequest, empty_response};
use tool_node::ShownBlob;

pub const SCHEME: &str = "tool";

const ICON_SUFFIX: &str = ".icon";
const DRAFT_SUFFIX: &str = ".draft";
const DRAFT_ICON_SUFFIX: &str = ".draft-icon";
const RENDER_SUFFIX: &str = ".render";
const RENDER_PROBE: &str = include_str!("../../toolkit/render-probe.js");

/// A label of a host holds 63 characters, so a tool's id takes two.
const LABEL_DIGITS: usize = 32;

// Inside a frame the driver runs its scripts with the frame's own eval.
#[cfg(feature = "e2e-tests")]
const DRIVER_SCRIPTS: &str = " 'unsafe-eval'";
#[cfg(not(feature = "e2e-tests"))]
const DRIVER_SCRIPTS: &str = "";

pub enum Folder<'a> {
    Tool(ToolId),
    Icon(ToolId),
    DraftOfEditor(&'a str),
    /// At its own address, as a tool's icon is: it is not among the page's files.
    IconOfDraft(&'a str),
    RenderOfEditor(&'a str),
}

impl fmt::Display for Folder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Folder::Tool(tool_id) => write!(f, "{}", labels_of(tool_id)),
            Folder::Icon(tool_id) => write!(f, "{}{ICON_SUFFIX}", labels_of(tool_id)),
            Folder::DraftOfEditor(editor_id) => write!(f, "{editor_id}{DRAFT_SUFFIX}"),
            Folder::IconOfDraft(editor_id) => write!(f, "{editor_id}{DRAFT_ICON_SUFFIX}"),
            Folder::RenderOfEditor(editor_id) => write!(f, "{editor_id}{RENDER_SUFFIX}"),
        }
    }
}

fn labels_of(tool_id: &ToolId) -> String {
    let hex = tool_id.to_string();
    let (start, end) = hex.split_at(LABEL_DIGITS);
    format!("{start}.{end}")
}

fn tool_id_in(labels: &str) -> Option<ToolId> {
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
    } else if let Some(editor_id) = folder.strip_suffix(DRAFT_ICON_SUFFIX) {
        Folder::IconOfDraft(editor_id_in(editor_id)?)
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

pub fn serve(
    folder: &Folder,
    request: &FolderRequest,
    preferred: &PreferredLanguages,
    found: Option<ShownBlob>,
) -> Response<Vec<u8>> {
    let found = found.map(|ShownBlob { bytes, mime }| match (request, folder) {
        (FolderRequest::File(tool_frame::TOOL_PAGE_PATH), Folder::RenderOfEditor(_)) => {
            FolderFile {
                bytes: with_probe(&bytes),
                mime,
            }
        }
        _ => FolderFile { bytes, mime },
    });
    tool_frame::serve(&folder.url(), DRIVER_SCRIPTS, request, preferred, found)
}

fn with_probe(page: &[u8]) -> Vec<u8> {
    tool_frame::with_tag_after_doctype(page, &format!("<script>{RENDER_PROBE}</script>"))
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
        serve(&folder, &request, &PreferredLanguages::default(), found)
    }

    #[test]
    fn a_tool_may_load_from_its_own_folder_alone() {
        let tool_id = ToolId::of(b"compra");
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
        let tool_id = ToolId::of(b"compra");
        for folder in [
            Folder::Tool(tool_id),
            Folder::Icon(tool_id),
            Folder::DraftOfEditor("some-editor"),
            Folder::IconOfDraft("some-editor"),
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
        let compra = host(Folder::Tool(ToolId::of(b"compra")));
        for elsewhere in ["localhost", "tool.localhost", "tauri.localhost"] {
            assert_ne!(compra, elsewhere);
            assert!(
                folder_and_path(&format!("tool://{elsewhere}/index.html").parse().unwrap())
                    .and_then(|(folder, path)| parse(folder, path))
                    .is_none()
            );
        }
        assert_ne!(compra, host(Folder::Tool(ToolId::of(b"menus"))));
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
        let probed = tool_frame::with_first_scripts(
            &with_probe(b"<h1>Hola</h1>"),
            &PreferredLanguages::default(),
        );
        assert_eq!(page.body(), &probed);
        let draft = served(
            Folder::DraftOfEditor("some-editor"),
            "index.html",
            Some(b"<h1>Hola</h1>"),
            None,
        );
        assert_eq!(
            draft.body(),
            &tool_frame::with_first_scripts(b"<h1>Hola</h1>", &PreferredLanguages::default())
        );
    }

    #[test]
    fn the_probe_never_ends_its_own_script() {
        assert!(!RENDER_PROBE.to_ascii_lowercase().contains("</script"));
    }
}
