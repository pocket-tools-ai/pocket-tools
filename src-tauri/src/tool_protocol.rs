use tauri::http::{Response, StatusCode, header};

use tool::ToolBundle;

use crate::{blobs::Blobs, editors::Editors, filesystem::FileSystem, tools::tool_dir};

pub const SCHEME: &str = "tool";
/// The shell's own way to show a blob: `blobs://localhost/<hash>`.
pub const BLOBS_SCHEME: &str = "blobs";

/// Every tool finds the tool API at this path inside its own folder.
const TOOL_API_PATH: &str = "__api.js";
const TOOL_API: &str = include_str!("../../toolkit/api.js");
/// A tool shows a blob through its own folder, since it can load nothing else.
const TOOL_BLOBS_PREFIX: &str = "__blobs/";
/// After a tool's id, its draft in the tool editor instead of its own files:
/// `tool://localhost/<tool id>.draft/<file path>`.
const DRAFT_SUFFIX: &str = ".draft";

// Android and Windows serve custom schemes as http://<scheme>.localhost.
#[cfg(any(windows, target_os = "android"))]
const OWN_FILES: &str = "http://tool.localhost";
#[cfg(not(any(windows, target_os = "android")))]
const OWN_FILES: &str = "tool:";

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

fn file_response(path: &str, contents: Vec<u8>) -> Response<Vec<u8>> {
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    Response::builder()
        .header(header::CONTENT_TYPE, content_type.as_ref())
        // The sandboxed frame has no origin, so even its own files are
        // cross-origin to it.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_SECURITY_POLICY, content_security_policy())
        .header(header::CACHE_CONTROL, "no-store")
        .body(contents)
        .expect("static headers and a body make a response")
}

/// Answers `tool://localhost/<tool id>/<file path>` from the tool's files,
/// or from its draft in the tool editor.
pub async fn respond(
    blobs: &Blobs,
    files: &FileSystem,
    editors: &Editors,
    uri_path: &str,
) -> Response<Vec<u8>> {
    let Some((tool_id, file_path)) = uri_path.trim_start_matches('/').split_once('/') else {
        return status(StatusCode::NOT_FOUND);
    };
    let (tool_id, draft) = match tool_id.strip_suffix(DRAFT_SUFFIX) {
        Some(tool_id) => (tool_id, true),
        None => (tool_id, false),
    };
    let Ok(dir) = tool_dir(files, tool_id) else {
        return status(StatusCode::NOT_FOUND);
    };
    if !dir.is_dir() {
        return status(StatusCode::NOT_FOUND);
    }
    if file_path == TOOL_API_PATH {
        return file_response(file_path, TOOL_API.as_bytes().to_vec());
    }
    if let Some(hash) = file_path.strip_prefix(TOOL_BLOBS_PREFIX) {
        return blob_response(blobs, hash).await;
    }
    if draft {
        return match editors.draft_file(tool_id, file_path) {
            Some(contents) => file_response(file_path, contents),
            None => status(StatusCode::NOT_FOUND),
        };
    }
    // Straight from its folder: showing a tool needs its files, not its rules
    // compiled.
    match ToolBundle::read_file_in(&dir, file_path) {
        Ok(contents) => file_response(file_path, contents),
        Err(_) => status(StatusCode::NOT_FOUND),
    }
}

async fn blob_response(blobs: &Blobs, hash: &str) -> Response<Vec<u8>> {
    match blobs.read(hash).await {
        Some(bytes) => file_response("blob", bytes),
        None => status(StatusCode::NOT_FOUND),
    }
}

pub async fn respond_with_blob(blobs: &Blobs, uri_path: &str) -> Response<Vec<u8>> {
    blob_response(blobs, uri_path.trim_start_matches('/')).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{blobs, filesystem::FileSystem, tools::installed_for_tests};

    async fn respond(files: &FileSystem, uri_path: &str) -> Response<Vec<u8>> {
        let (_folder, blobs) = blobs::temporary().await;
        super::respond(&blobs, files, &Editors::new(None), uri_path).await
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
    async fn serves_blobs_to_the_shell_and_inside_every_tool() {
        let (_folder, files, tool_id) = files_with_tool();
        let (_blobs_folder, blobs) = blobs::temporary().await;
        let hash = blobs.put(b"a picture").await.unwrap();

        let to_shell = respond_with_blob(&blobs, &format!("/{hash}")).await;
        assert_eq!(to_shell.body().as_slice(), b"a picture");

        let editors = Editors::new(None);
        let to_tool = super::respond(
            &blobs,
            &files,
            &editors,
            &format!("/{tool_id}/__blobs/{hash}"),
        )
        .await;
        assert_eq!(to_tool.body().as_slice(), b"a picture");

        let unknown = super::respond(
            &blobs,
            &files,
            &editors,
            &format!("/{tool_id}/__blobs/nope"),
        )
        .await;
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    }
}
