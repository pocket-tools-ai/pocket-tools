//! What puts a tool on screen, wherever it is shown: the tool API every tool
//! finds in its own folder, and how that folder's files are served, each
//! with the policy that keeps the tool to its folder. The app serves a
//! tool's folder at `tool://`; the web viewer serves it over https. Neither
//! is assumed here: whoever serves says where the folder is.

use http::{Response, StatusCode, header};
use tool::BlobHash;

/// Every tool finds the tool API at this path inside its own folder.
pub const TOOL_API_PATH: &str = "__api.js";
/// The tool API, the same wherever the tool runs.
pub const TOOL_API: &str = include_str!("../../../toolkit/api.js");
/// A tool shows a blob through its own folder, since it can load nothing else.
pub const TOOL_BLOBS_PREFIX: &str = "__blobs/";
/// Goes first in every page of a tool: it tells whoever shows the tool what
/// went wrong in it.
pub const ERROR_REPORTER: &str = include_str!("../../../toolkit/error-reporter.js");

/// What a tool's page asks for, by its path inside the tool's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRequest<'a> {
    ToolApi,
    Blob(BlobHash),
    File(&'a str),
}

impl<'a> FolderRequest<'a> {
    /// What the path inside the folder asks for; nothing for a blob that is
    /// no hash.
    pub fn parse(file_path: &'a str) -> Option<Self> {
        if file_path == TOOL_API_PATH {
            return Some(FolderRequest::ToolApi);
        }
        if let Some(hash) = file_path.strip_prefix(TOOL_BLOBS_PREFIX) {
            return Some(FolderRequest::Blob(hash.parse().ok()?));
        }
        Some(FolderRequest::File(file_path))
    }
}

/// What the folder has for a request: its bytes, and what they are,
/// if that was said when they were stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderFile {
    pub bytes: Vec<u8>,
    pub mime: Option<String>,
}

/// A tool may load the files of its own folder, at `folder_url` (ending in
/// `/`), and nothing else: no network, no other tool. `extra_scripts` are
/// more script sources, such as a test driver's.
pub fn content_security_policy(folder_url: &str, extra_scripts: &str) -> String {
    format!(
        "default-src {folder_url} data: blob: 'unsafe-inline'{extra_scripts}; form-action 'none'"
    )
}

/// What was said of the contents, or else what the path says of a file,
/// or else what the bytes look like.
pub fn content_type(request: &FolderRequest, found: &FolderFile) -> String {
    if let Some(said) = found.mime.as_ref().filter(|said| !said.is_empty()) {
        return said.clone();
    }
    if let FolderRequest::File(path) = request {
        return mime_guess::from_path(path)
            .first_or_octet_stream()
            .to_string();
    }
    let bytes = &found.bytes;
    if let Some(kind) = infer::get(bytes) {
        return kind.mime_type().to_string();
    }
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_lowercase();
    if start.contains("<svg") {
        return "image/svg+xml".to_string();
    }
    "application/octet-stream".to_string()
}

pub fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .body(Vec::new())
        .expect("a status and an empty body make a response")
}

/// The response to what was asked of the folder at `folder_url`, from
/// `found`, what holds the folder's files found for it: nothing is needed
/// for the tool API, which is the same in every folder. Not found, and a
/// tool may try again, when nothing was.
pub fn serve(
    folder_url: &str,
    extra_scripts: &str,
    request: &FolderRequest,
    found: Option<FolderFile>,
) -> Response<Vec<u8>> {
    let found = match (request, found) {
        (FolderRequest::ToolApi, _) => FolderFile {
            bytes: TOOL_API.as_bytes().to_vec(),
            mime: Some("text/javascript".to_string()),
        },
        (_, Some(found)) => found,
        (_, None) => return status(StatusCode::NOT_FOUND),
    };
    let content_type = content_type(request, &found);
    let body = if content_type.starts_with("text/html") {
        with_script_first(&found.bytes, ERROR_REPORTER)
    } else {
        found.bytes
    };
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        // The sandboxed frame has no origin, so even its own files are
        // cross-origin to it, and its module scripts are fetched as such.
        // Its policy is what keeps it to its own folder.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            header::CONTENT_SECURITY_POLICY,
            content_security_policy(folder_url, extra_scripts),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .expect("static headers and a body make a response")
}

/// Puts `script` in a page before anything of the tool's: after the start of
/// its `<head>`, or else of its `<html>`, or else after its doctype, so the
/// page does not fall into quirks mode.
pub fn with_script_first(page: &[u8], script: &str) -> Vec<u8> {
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
    format!("{}<script>{script}</script>{}", &page[..at], &page[at..]).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = "https://eina.example/__tool/abc/";

    fn served(file_path: &str, found: Option<&[u8]>, mime: Option<&str>) -> Response<Vec<u8>> {
        let request = FolderRequest::parse(file_path).expect("a path in a folder");
        let found = found.map(|bytes| FolderFile {
            bytes: bytes.to_vec(),
            mime: mime.map(str::to_string),
        });
        serve(FOLDER, "", &request, found)
    }

    #[test]
    fn a_file_is_served_with_the_type_its_path_says() {
        let page = served("index.html", Some(b"<h1>Hola</h1>"), None);
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()[header::CONTENT_TYPE], "text/html");
        assert_eq!(
            served("nope.js", None, None).status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn every_page_reports_what_goes_wrong_in_it() {
        let reporter = format!("<script>{ERROR_REPORTER}</script>");
        let page = served("index.html", Some(b"<h1>Hola</h1>"), None);
        assert!(page.body().starts_with(reporter.as_bytes()));
        let script = served("app.js", Some(b"go()"), None);
        assert_eq!(script.body().as_slice(), b"go()");
        assert!(!ERROR_REPORTER.to_ascii_lowercase().contains("</script"));
    }

    #[test]
    fn a_script_put_first_goes_before_anything_of_the_tools() {
        let first =
            |page: &str| String::from_utf8(with_script_first(page.as_bytes(), "x")).unwrap();
        assert!(first(
            "<!DOCTYPE html>\n<HTML lang=\"ca\"><Head>\n<script type=\"module\" src=\"app.js\"></script></head></HTML>",
        )
        .starts_with("<!DOCTYPE html>\n<HTML lang=\"ca\"><Head><script>x</script>\n<script"));
        assert!(
            first("<!doctype html><html><header>x</header></html>")
                .starts_with("<!doctype html><html><script>x</script><header>")
        );
        assert!(
            first("<!doctype html><h1>Hola</h1>")
                .starts_with("<!doctype html><script>x</script><h1>")
        );
        assert_eq!(first("<h1>Hola</h1>"), "<script>x</script><h1>Hola</h1>");
    }

    #[test]
    fn a_tool_may_load_from_its_own_folder_alone() {
        let page = served("index.html", Some(b""), None);
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.starts_with(&format!("default-src {FOLDER} ")),
            "{policy}"
        );
        assert!(policy.ends_with("form-action 'none'"), "{policy}");
    }

    #[test]
    fn the_tool_api_is_in_every_folder() {
        let api = served(TOOL_API_PATH, None, None);
        assert_eq!(api.status(), StatusCode::OK);
        assert_eq!(api.body().as_slice(), TOOL_API.as_bytes());
    }

    #[test]
    fn a_blob_has_the_type_it_was_stored_as_or_looks_like() {
        let blob = |hash: &str| format!("{TOOL_BLOBS_PREFIX}{hash}");
        let hash = BlobHash::of(b"a picture").to_string();
        let said = served(&blob(&hash), Some(b"a picture"), Some("image/png"));
        assert_eq!(said.headers()[header::CONTENT_TYPE], "image/png");
        let sniffed = served(&blob(&hash), Some(b"<svg/>"), Some(""));
        assert_eq!(sniffed.headers()[header::CONTENT_TYPE], "image/svg+xml");
        assert!(FolderRequest::parse(&blob("nope")).is_none());
    }
}
