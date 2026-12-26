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
pub const TOOL_PAGE_PATH: &str = "index.html";
pub const ERROR_REPORTER_PATH: &str = "__error-reporter.js";
const ERROR_REPORTER: &str = include_str!("../../../toolkit/error-reporter.js");

/// What a tool's page asks for, by its path inside the tool's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRequest<'a> {
    ToolApi,
    ErrorReporter,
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
        if file_path == ERROR_REPORTER_PATH {
            return Some(FolderRequest::ErrorReporter);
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
        "default-src {folder_url} data: blob: 'unsafe-inline' 'wasm-unsafe-eval'{extra_scripts}; form-action 'none'"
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

/// With a policy too: a tool can put a frame of its own on an address with no
/// file, a page of its origin whose `fetch` it could then use.
pub fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'")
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
        (FolderRequest::ErrorReporter, _) => FolderFile {
            bytes: ERROR_REPORTER.as_bytes().to_vec(),
            mime: Some("text/javascript".to_string()),
        },
        (_, Some(found)) => found,
        (_, None) => return status(StatusCode::NOT_FOUND),
    };
    let content_type = content_type(request, &found);
    // Only the page the frame loads: another of the tool's files may be
    // fetched as data, and must come as it is. A tool is that one page, so
    // none links to another that would go without it.
    let body = if *request == FolderRequest::File(TOOL_PAGE_PATH) {
        with_error_reporter(&found.bytes)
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

// Loaded, not written into the page: its few bytes leave the page's own
// `<meta charset>` within the first 1024, where a browser looks for it.
pub fn with_error_reporter(page: &[u8]) -> Vec<u8> {
    with_tag_after_doctype(
        page,
        &format!("<script src=\"./{ERROR_REPORTER_PATH}\"></script>"),
    )
}

/// A browser keeps a page out of quirks mode only if its doctype comes first,
/// after any byte order mark, whitespace and comments: so the doctype is
/// looked for only there, and the tag goes after it, where a browser takes a
/// script into the page's head. Without one, the tag goes after any byte
/// order mark. The page must be UTF-8 or ASCII-compatible, as a tool's files
/// always are; its bytes are otherwise kept as they are.
pub fn with_tag_after_doctype(page: &[u8], tag: &str) -> Vec<u8> {
    const BOM: &[u8] = b"\xEF\xBB\xBF";
    let lowercase = page.to_ascii_lowercase();
    let mut at = if page.starts_with(BOM) { BOM.len() } else { 0 };
    let after_bom = at;
    loop {
        at += lowercase[at..]
            .iter()
            .take_while(|byte| byte.is_ascii_whitespace())
            .count();
        let rest = &lowercase[at..];
        let Some(comment_end) = rest
            .starts_with(b"<!--")
            .then(|| rest.windows(3).position(|window| window == b"-->"))
            .flatten()
        else {
            break;
        };
        at += comment_end + 3;
    }
    let end_of_doctype = lowercase[at..]
        .starts_with(b"<!doctype")
        .then(|| lowercase[at..].iter().position(|byte| *byte == b'>'))
        .flatten()
        .map(|closing| at + closing + 1);
    let at = end_of_doctype.unwrap_or(after_bom);
    [&page[..at], tag.as_bytes(), &page[at..]].concat()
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
    fn the_tools_page_reports_what_goes_wrong_in_it() {
        let page = served(TOOL_PAGE_PATH, Some(b"<h1>Hola</h1>"), None);
        let loading = format!("<script src=\"./{ERROR_REPORTER_PATH}\"></script>");
        assert!(page.body().starts_with(loading.as_bytes()));
        let reporter = served(ERROR_REPORTER_PATH, None, None);
        assert_eq!(reporter.body().as_slice(), ERROR_REPORTER.as_bytes());
        assert_eq!(reporter.headers()[header::CONTENT_TYPE], "text/javascript");
        // Its other files come as they are, also those it fetches as data.
        let script = served("app.js", Some(b"go()"), None);
        assert_eq!(script.body().as_slice(), b"go()");
        let fragment = served("help.html", Some(b"<p>Ajuda</p>"), None);
        assert_eq!(fragment.body().as_slice(), b"<p>Ajuda</p>");
    }

    #[test]
    fn a_tag_after_the_doctype_never_goes_inside_the_tools_scripts_or_comments() {
        let first =
            |page: &str| String::from_utf8(with_tag_after_doctype(page.as_bytes(), "<x>")).unwrap();
        let in_a_string =
            r#"<!doctype html><body><script>f.srcdoc = "<html><head></head>";</script>"#;
        assert_eq!(
            first(in_a_string),
            format!("<!doctype html><x>{}", &in_a_string[15..])
        );
        let in_a_comment = "<!doctype html><!-- <head> --><html><head></head></html>";
        assert_eq!(
            first(in_a_comment),
            "<!doctype html><x><!-- <head> --><html><head></head></html>"
        );
        // Nor before a doctype that a comment comes before.
        assert_eq!(
            first("<!-- made by Marta --><!DOCTYPE html><html></html>"),
            "<!-- made by Marta --><!DOCTYPE html><x><html></html>"
        );
        assert_eq!(
            first("<!-- uses <script> modules -->\n<!DOCTYPE html><html></html>"),
            "<!-- uses <script> modules -->\n<!DOCTYPE html><x><html></html>"
        );
    }

    #[test]
    fn a_tag_after_the_doctype_keeps_the_pages_bytes_and_byte_order_mark() {
        // "què" in windows-1252, which is no UTF-8.
        let page = b"<!doctype html><meta charset=windows-1252><p>qu\xE8</p>";
        let scripted = with_tag_after_doctype(page, "<x>");
        assert_eq!(
            scripted,
            b"<!doctype html><x><meta charset=windows-1252><p>qu\xE8</p>"
        );
        let with_bom = with_tag_after_doctype(b"\xEF\xBB\xBF<h1>Hola</h1>", "<x>");
        assert_eq!(with_bom, b"\xEF\xBB\xBF<x><h1>Hola</h1>");
    }

    #[test]
    fn a_tag_after_the_doctype_goes_right_after_the_doctype() {
        let first =
            |page: &str| String::from_utf8(with_tag_after_doctype(page.as_bytes(), "<x>")).unwrap();
        assert_eq!(
            first("<!DOCTYPE html>\n<HTML lang=\"ca\"><Head></head></HTML>"),
            "<!DOCTYPE html><x>\n<HTML lang=\"ca\"><Head></head></HTML>"
        );
        assert_eq!(first("<h1>Hola</h1>"), "<x><h1>Hola</h1>");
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
    fn a_missing_file_is_no_way_out_of_the_policy() {
        let missing = served("nope", None, None);
        let policy = &missing.headers()[header::CONTENT_SECURITY_POLICY];
        assert_eq!(policy, "default-src 'none'");
    }

    #[test]
    fn a_tool_may_run_webassembly_but_not_eval() {
        let policy = content_security_policy(FOLDER, "");
        assert!(policy.contains(" 'wasm-unsafe-eval'"), "{policy}");
        assert!(!policy.contains(" 'unsafe-eval'"), "{policy}");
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
