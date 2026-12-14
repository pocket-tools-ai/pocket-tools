use tauri::http::{Response, StatusCode, header};

use tool::BlobHash;

use crate::editors::Editors;

pub const SCHEME: &str = "tool";

/// Every tool finds the tool API at this path inside its own folder.
const TOOL_API_PATH: &str = "__api.js";
const TOOL_API: &str = include_str!("../../toolkit/api.js");
/// Every tool finds the app's own Framework7 in this folder inside its own,
/// so it looks like the app without carrying a copy.
const FRAMEWORK7_PREFIX: &str = "__framework7/";
const FRAMEWORK7_FILES: [(&str, &[u8]); 6] = [
    (
        "framework7.js",
        include_bytes!("../../toolkit/framework7/framework7.js"),
    ),
    (
        "framework7.css",
        include_bytes!("../../toolkit/framework7/framework7.css"),
    ),
    (
        "framework7-bundle.js",
        include_bytes!("../../ui/node_modules/framework7/framework7-bundle.min.js"),
    ),
    (
        "framework7-bundle.css",
        include_bytes!("../../ui/node_modules/framework7/framework7-bundle.min.css"),
    ),
    (
        "fonts/Framework7Icons-Regular.woff2",
        include_bytes!("../../toolkit/framework7/fonts/Framework7Icons-Regular.woff2"),
    ),
    (
        "fonts/material-icons.woff2",
        include_bytes!("../../toolkit/framework7/fonts/material-icons.woff2"),
    ),
];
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
#[cfg(any(windows, target_os = "android"))]
const OWN_FILES: &str = "http://tool.localhost";
#[cfg(not(any(windows, target_os = "android")))]
const OWN_FILES: &str = "tool:";

/// A blob as a tool shows it: its bytes, and what the tool said they are
/// when it stored them on this device.
pub type ShownBlob = (Vec<u8>, Option<String>);

/// Where tools' files and the blobs they show come from.
// Only ever awaited on a type that is known, so its futures are as `Send`
// as they are.
#[allow(async_fn_in_trait)]
pub trait ToolBlobs {
    /// A blob of the tool's, through its node, which reads private ones.
    async fn tool_blob(&self, tool_id: &str, blob: &BlobHash) -> Option<ShownBlob>;

    /// A blob on this device, as it is stored.
    async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>>;

    /// One file of the bundle the tool runs.
    async fn tool_file(&self, tool_id: &str, path: &str) -> Option<Vec<u8>>;
}

/// A tool may load its own files and nothing else: no network, no other tool.
fn content_security_policy() -> String {
    format!("default-src {OWN_FILES} data: blob: 'unsafe-inline'; form-action 'none'")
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
        Some((bytes, said)) => response(&blob_type(&bytes, said), bytes),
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
pub async fn respond(
    tools: &impl ToolBlobs,
    editors: &Editors,
    uri_path: &str,
) -> Response<Vec<u8>> {
    let Some((id, file_path)) = uri_path.trim_start_matches('/').split_once('/') else {
        return status(StatusCode::NOT_FOUND);
    };
    let rendered_by = id.strip_suffix(RENDER_SUFFIX);
    let draft_of = id.strip_suffix(DRAFT_SUFFIX).or(rendered_by);
    if file_path == TOOL_API_PATH {
        return file_response(file_path, TOOL_API.as_bytes().to_vec());
    }
    if let Some(hash) = file_path.strip_prefix(TOOL_BLOBS_PREFIX) {
        let Ok(hash) = hash.parse::<BlobHash>() else {
            return status(StatusCode::NOT_FOUND);
        };
        let shown = match draft_of {
            Some(editor_id) => match editors.draft_blob(editor_id, &hash).await {
                Some(shown) => Some(shown),
                // What the copy of the tool's data names.
                None => tools.device_blob(&hash).await.map(|bytes| (bytes, None)),
            },
            None => tools.tool_blob(id, &hash).await,
        };
        return blob_response(shown);
    }
    if let Some(name) = file_path.strip_prefix(FRAMEWORK7_PREFIX) {
        return match FRAMEWORK7_FILES.iter().find(|(file, _)| *file == name) {
            Some((_, contents)) => file_response(name, contents.to_vec()),
            None => status(StatusCode::NOT_FOUND),
        };
    }
    let contents = match (rendered_by, draft_of) {
        (Some(editor_id), _) => {
            editors
                .rendered_file(editor_id, file_path)
                .map(|contents| match file_path {
                    RENDERED_PAGE => with_probe(&contents),
                    _ => contents,
                })
        }
        (None, Some(editor_id)) => editors.draft_file(editor_id, file_path),
        (None, None) => tools.tool_file(id, file_path).await,
    };
    match contents {
        Some(contents) => file_response(file_path, contents),
        None => status(StatusCode::NOT_FOUND),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;
    use crate::tools::test_device::shopping_list;

    const TOOL_ID: &str = "0000000000000000000000000000000000000000000000000000000000000001";

    /// A tool's files and the blobs it shows, as if this device had them.
    #[derive(Default)]
    struct Device {
        files: BTreeMap<String, Vec<u8>>,
        blobs: HashMap<BlobHash, ShownBlob>,
    }

    impl ToolBlobs for Device {
        async fn tool_blob(&self, _tool_id: &str, blob: &BlobHash) -> Option<ShownBlob> {
            self.blobs.get(blob).cloned()
        }

        async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>> {
            self.blobs.get(blob).map(|(bytes, _)| bytes.clone())
        }

        async fn tool_file(&self, tool_id: &str, path: &str) -> Option<Vec<u8>> {
            (tool_id == TOOL_ID).then(|| self.files.get(path).cloned())?
        }
    }

    fn with_tool() -> Device {
        Device {
            files: shopping_list("Compra"),
            ..Device::default()
        }
    }

    async fn respond(device: &Device, uri_path: &str) -> Response<Vec<u8>> {
        super::respond(device, &Editors::new(None), uri_path).await
    }

    #[tokio::test]
    async fn serves_a_tools_own_files_with_their_type() {
        let device = with_tool();
        let response = respond(&device, &format!("/{TOOL_ID}/index.html")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html");
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );

        let nested = respond(&device, &format!("/{TOOL_ID}/topics/items/topic.json")).await;
        assert_eq!(nested.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn serves_the_tool_api_inside_every_tool() {
        let response = respond(&with_tool(), &format!("/{TOOL_ID}/__api.js")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.body().as_slice(), TOOL_API.as_bytes());
    }

    #[tokio::test]
    async fn serves_framework7_inside_every_tool() {
        let device = with_tool();
        for (name, content_type) in [
            ("framework7.js", "text/javascript"),
            ("framework7-bundle.js", "text/javascript"),
            ("framework7.css", "text/css"),
            ("fonts/material-icons.woff2", "font/woff2"),
        ] {
            let response = respond(&device, &format!("/{TOOL_ID}/__framework7/{name}")).await;
            assert_eq!(response.status(), StatusCode::OK, "{name}");
            assert_eq!(response.headers()[header::CONTENT_TYPE], content_type);
        }
        let missing = respond(&device, &format!("/{TOOL_ID}/__framework7/nope.js")).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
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

    #[tokio::test]
    async fn what_no_check_renders_is_not_found() {
        let response = respond(&with_tool(), "/some-editor.render/index.html").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        // The tool API and Framework7 are there as in any tool.
        let api = respond(&with_tool(), "/some-editor.render/__api.js").await;
        assert_eq!(api.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn a_missing_file_or_tool_is_not_found() {
        let device = with_tool();
        let response = respond(&device, &format!("/{TOOL_ID}/nope.js")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let no_tool = respond(&device, "/../credentials.json").await;
        assert_eq!(no_tool.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn serves_blobs_inside_every_tool_with_the_type_they_were_stored_as() {
        let picture = BlobHash::of(b"a picture");
        let drawing = BlobHash::of(b"<svg/>");
        let device = Device {
            blobs: HashMap::from([
                (
                    picture,
                    (b"a picture".to_vec(), Some("image/png".to_string())),
                ),
                (drawing, (b"<svg/>".to_vec(), None)),
            ]),
            ..with_tool()
        };
        let served =
            async |hash: String| respond(&device, &format!("/{TOOL_ID}/__blobs/{hash}")).await;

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
    }
}
