use tauri::http::{Response, StatusCode, header};

use tool::{BlobHash, ToolBundle};

use crate::{editors::Editors, filesystem::FileSystem, tools::tool_dir};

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

// Android and Windows serve custom schemes as http://<scheme>.localhost.
#[cfg(any(windows, target_os = "android"))]
const OWN_FILES: &str = "http://tool.localhost";
#[cfg(not(any(windows, target_os = "android")))]
const OWN_FILES: &str = "tool:";

/// A blob as a tool shows it: its bytes, and what the tool said they are
/// when it stored them on this device.
pub type ShownBlob = (Vec<u8>, Option<String>);

/// Where the blobs tools show come from.
// Only ever awaited on a type that is known, so its futures are as `Send`
// as they are.
#[allow(async_fn_in_trait)]
pub trait ToolBlobs {
    /// A blob of the tool's, through its node, which reads private ones.
    async fn tool_blob(&self, tool_id: &str, blob: &BlobHash) -> Option<ShownBlob>;

    /// A blob on this device, as it is stored.
    async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>>;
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

/// Answers `tool://localhost/<tool id>/<file path>` from the tool's files,
/// and `tool://localhost/<editor id>.draft/<file path>` from the draft of a
/// tool editor.
pub async fn respond(
    blobs: &impl ToolBlobs,
    files: &FileSystem,
    editors: &Editors,
    uri_path: &str,
) -> Response<Vec<u8>> {
    let Some((id, file_path)) = uri_path.trim_start_matches('/').split_once('/') else {
        return status(StatusCode::NOT_FOUND);
    };
    let draft_of = id.strip_suffix(DRAFT_SUFFIX);
    let dir = match draft_of {
        Some(_) => None,
        None => match tool_dir(files, id) {
            Ok(dir) if dir.is_dir() => Some(dir),
            _ => return status(StatusCode::NOT_FOUND),
        },
    };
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
                None => blobs.device_blob(&hash).await.map(|bytes| (bytes, None)),
            },
            None => blobs.tool_blob(id, &hash).await,
        };
        return blob_response(shown);
    }
    if let Some(name) = file_path.strip_prefix(FRAMEWORK7_PREFIX) {
        return match FRAMEWORK7_FILES.iter().find(|(file, _)| *file == name) {
            Some((_, contents)) => file_response(name, contents.to_vec()),
            None => status(StatusCode::NOT_FOUND),
        };
    }
    let contents = match (draft_of, dir) {
        (Some(editor_id), _) => editors.draft_file(editor_id, file_path),
        // Straight from its folder: showing a tool needs its files, not its
        // rules compiled.
        (None, Some(dir)) => ToolBundle::read_file_in(&dir, file_path).ok(),
        (None, None) => None,
    };
    match contents {
        Some(contents) => file_response(file_path, contents),
        None => status(StatusCode::NOT_FOUND),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{filesystem::FileSystem, tools::installed_for_tests};

    fn no_editors() -> Editors {
        Editors::new(None)
    }

    /// Blobs a test puts on the device, as if a tool's node had them.
    #[derive(Default)]
    struct DeviceBlobs(HashMap<BlobHash, ShownBlob>);

    impl ToolBlobs for DeviceBlobs {
        async fn tool_blob(&self, _tool_id: &str, blob: &BlobHash) -> Option<ShownBlob> {
            self.0.get(blob).cloned()
        }

        async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>> {
            self.0.get(blob).map(|(bytes, _)| bytes.clone())
        }
    }

    async fn respond(files: &FileSystem, uri_path: &str) -> Response<Vec<u8>> {
        super::respond(&DeviceBlobs::default(), files, &no_editors(), uri_path).await
    }

    fn files_with_tool() -> (tempfile::TempDir, FileSystem, String) {
        let (folder, files) = FileSystem::temporary();
        let created = installed_for_tests(&files, "Compra");
        (folder, files, created)
    }

    #[tokio::test]
    async fn serves_a_tools_own_files_with_their_type() {
        let (_folder, files, tool_id) = files_with_tool();
        let response = respond(&files, &format!("/{tool_id}/index.html")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html");
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );

        let nested = respond(&files, &format!("/{tool_id}/topics/items/topic.json")).await;
        assert_eq!(nested.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn serves_the_tool_api_inside_every_tool() {
        let (_folder, files, tool_id) = files_with_tool();
        let response = respond(&files, &format!("/{tool_id}/__api.js")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.body().as_slice(), TOOL_API.as_bytes());
    }

    #[tokio::test]
    async fn serves_framework7_inside_every_tool() {
        let (_folder, files, tool_id) = files_with_tool();
        for (name, content_type) in [
            ("framework7.js", "text/javascript"),
            ("framework7-bundle.js", "text/javascript"),
            ("framework7.css", "text/css"),
            ("fonts/material-icons.woff2", "font/woff2"),
        ] {
            let response = respond(&files, &format!("/{tool_id}/__framework7/{name}")).await;
            assert_eq!(response.status(), StatusCode::OK, "{name}");
            assert_eq!(response.headers()[header::CONTENT_TYPE], content_type);
        }
        let missing = respond(&files, &format!("/{tool_id}/__framework7/nope.js")).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn nothing_outside_the_tool_is_served() {
        let (_folder, files, tool_id) = files_with_tool();
        files.credentials().unwrap();
        let escaped = respond(&files, &format!("/{tool_id}/../../credentials.json")).await;
        assert_eq!(escaped.status(), StatusCode::NOT_FOUND);
        let no_tool = respond(&files, "/../credentials.json").await;
        assert_eq!(no_tool.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_missing_file_is_not_found() {
        let (_folder, files, tool_id) = files_with_tool();
        let response = respond(&files, &format!("/{tool_id}/nope.js")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn serves_blobs_inside_every_tool_with_the_type_they_were_stored_as() {
        let (_folder, files, tool_id) = files_with_tool();
        let picture = BlobHash::of(b"a picture");
        let drawing = BlobHash::of(b"<svg/>");
        let blobs = DeviceBlobs(HashMap::from([
            (
                picture,
                (b"a picture".to_vec(), Some("image/png".to_string())),
            ),
            (drawing, (b"<svg/>".to_vec(), None)),
        ]));
        let editors = no_editors();
        let served = |hash: String| {
            let path = format!("/{tool_id}/__blobs/{hash}");
            let (blobs, files, editors) = (&blobs, &files, &editors);
            async move { super::respond(blobs, files, editors, &path).await }
        };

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
