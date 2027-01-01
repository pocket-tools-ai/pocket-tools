//! Shared by the app and the web viewer, so it assumes neither: whoever serves
//! a tool's folder says where it is.

use http::{Response, StatusCode, header};
use tool::{BlobHash, PreferredLanguages, ToolTexts};

pub const TOOL_API_PATH: &str = "__api.js";
pub const TOOL_API: &str = include_str!("../../../toolkit/api.js");
/// In the tool's own folder, since it can load nothing else.
pub const TOOL_BLOBS_PREFIX: &str = "__blobs/";
pub const TOOL_PAGE_PATH: &str = "index.html";
pub const ERROR_REPORTER_PATH: &str = "__error-reporter.js";
const ERROR_REPORTER: &str = include_str!("../../../toolkit/error-reporter.js");
pub const FETCH_PATH: &str = "__fetch.js";
const FETCH: &str = include_str!("../../../toolkit/fetch.js");
pub const EXTERNAL_PAGES_SCRIPT_PATH: &str = "__external-pages.js";
const EXTERNAL_PAGES_SCRIPT: &str = include_str!("../../../toolkit/external-pages.js");
/// In the tool's own folder too: its frames can show nothing else.
pub const EXTERNAL_PAGES_PREFIX: &str = "__external-pages/";
pub const OUTSIDE_LINKS_PATH: &str = "__outside-links.js";
const OUTSIDE_LINKS: &str = include_str!("../../../toolkit/outside-links.js");

pub const TEXTS_PATH: &str = "__texts.js";
const TEXTS: &str = include_str!("../../../toolkit/texts.js");

/// What the page that frames a tool says, in the address of the tool's page,
/// of who looks at it: `?languages=ca-ES,en`.
pub fn preferred_languages(query: Option<&str>) -> PreferredLanguages {
    let asked = form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .find(|(name, _)| name == "languages");
    let asked = asked.map(|(_, languages)| languages.into_owned());
    asked
        .unwrap_or_default()
        .split(',')
        .filter(|language| is_plain_language(language))
        .collect()
}

/// It goes into the page's own markup.
fn is_plain_language(language: &str) -> bool {
    !language.is_empty()
        && language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

pub fn texts_file(texts: &ToolTexts) -> FolderFile {
    let json = serde_json::to_string(texts).expect("texts are plain JSON");
    FolderFile {
        bytes: format!("window.toolTexts = {json};\n{TEXTS}").into_bytes(),
        mime: Some("text/javascript".to_string()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRequest<'a> {
    ToolApi,
    ErrorReporter,
    Fetch,
    ExternalPagesScript,
    /// By its id, which whoever opened it for the tool knows.
    ExternalPage(&'a str),
    OutsideLinks,
    /// Those of the tool, for the languages its address says.
    Texts,
    Blob(BlobHash),
    File(&'a str),
}

impl<'a> FolderRequest<'a> {
    pub fn parse(file_path: &'a str) -> Option<Self> {
        if file_path == TOOL_API_PATH {
            return Some(FolderRequest::ToolApi);
        }
        if file_path == ERROR_REPORTER_PATH {
            return Some(FolderRequest::ErrorReporter);
        }
        if file_path == FETCH_PATH {
            return Some(FolderRequest::Fetch);
        }
        if file_path == EXTERNAL_PAGES_SCRIPT_PATH {
            return Some(FolderRequest::ExternalPagesScript);
        }
        if let Some(id) = file_path.strip_prefix(EXTERNAL_PAGES_PREFIX) {
            return Some(FolderRequest::ExternalPage(id));
        }
        if file_path == OUTSIDE_LINKS_PATH {
            return Some(FolderRequest::OutsideLinks);
        }
        if file_path == TEXTS_PATH {
            return Some(FolderRequest::Texts);
        }
        if let Some(hash) = file_path.strip_prefix(TOOL_BLOBS_PREFIX) {
            return Some(FolderRequest::Blob(hash.parse().ok()?));
        }
        Some(FolderRequest::File(file_path))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderFile {
    pub bytes: Vec<u8>,
    pub mime: Option<String>,
}

/// `folder_url` ends in `/`. `extra_scripts` are more sources, with a space
/// before each.
pub fn content_security_policy(folder_url: &str, extra_scripts: &str) -> String {
    format!(
        "default-src {folder_url} data: blob: 'unsafe-inline' 'wasm-unsafe-eval'{extra_scripts}; form-action 'none'"
    )
}

pub fn content_type_of(path: &str) -> String {
    mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string()
}

pub fn content_type(request: &FolderRequest, found: &FolderFile) -> String {
    if let Some(said) = found.mime.as_ref().filter(|said| !said.is_empty()) {
        return said.clone();
    }
    if let FolderRequest::File(path) = request {
        return content_type_of(path);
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
pub fn empty_response(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'")
        .body(Vec::new())
        .expect("a status and an empty body make a response")
}

pub fn serve(
    folder_url: &str,
    extra_scripts: &str,
    request: &FolderRequest,
    preferred: &PreferredLanguages,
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
        (FolderRequest::Fetch, _) => FolderFile {
            bytes: FETCH.as_bytes().to_vec(),
            mime: Some("text/javascript".to_string()),
        },
        (FolderRequest::ExternalPagesScript, _) => FolderFile {
            bytes: EXTERNAL_PAGES_SCRIPT.as_bytes().to_vec(),
            mime: Some("text/javascript".to_string()),
        },
        (FolderRequest::OutsideLinks, _) => FolderFile {
            bytes: OUTSIDE_LINKS.as_bytes().to_vec(),
            mime: Some("text/javascript".to_string()),
        },
        (_, Some(found)) => found,
        (_, None) => return empty_response(StatusCode::NOT_FOUND),
    };
    let content_type = content_type(request, &found);
    // Only the page the frame loads: the tool may fetch its other files as
    // data.
    let body = if *request == FolderRequest::File(TOOL_PAGE_PATH) {
        with_first_scripts(&found.bytes, preferred)
    } else {
        found.bytes
    };
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        // The sandboxed frame has no origin, so even its own files are
        // cross-origin to it. Its policy keeps it to its folder.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            header::CONTENT_SECURITY_POLICY,
            content_security_policy(folder_url, extra_scripts),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .expect("static headers and a body make a response")
}

/// A page of another domain, inside one of the app's: a tool's own policy lets
/// it frame nothing from outside its folder, and only this one's lets in this
/// domain, wherever the page then leads. `url` is a parsed one, and `source`
/// its scheme and host.
pub fn external_page_response(url: &str, source: &str) -> Response<Vec<u8>> {
    let url = url
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;");
    // The domain learns the origin it is shown in and no more, which some,
    // such as YouTube, need to show anything.
    let page = format!(
        r#"<!doctype html>
<meta charset="utf-8" />
<style>
	html, body {{ height: 100%; margin: 0; }}
	iframe {{ display: block; width: 100%; height: 100%; border: 0; }}
</style>
<iframe src="{url}" allow="autoplay; fullscreen; picture-in-picture" referrerpolicy="strict-origin"></iframe>
"#
    );
    Response::builder()
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(
            header::CONTENT_SECURITY_POLICY,
            format!(
                "default-src 'none'; style-src 'unsafe-inline'; frame-src {source}; base-uri 'none'; form-action 'none'"
            ),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(page.into_bytes())
        .expect("static headers and a body make a response")
}

// Loaded, not written into the page: their few bytes leave the page's own
// `<meta charset>` within the first 1024, where a browser looks for it.
pub fn with_first_scripts(page: &[u8], preferred: &PreferredLanguages) -> Vec<u8> {
    let languages: Vec<&str> = preferred.iter().collect();
    let languages = languages.join(",");
    with_tag_after_doctype(
        page,
        &format!(
            "<script src=\"./{ERROR_REPORTER_PATH}\"></script><script src=\"./{FETCH_PATH}\"></script><script src=\"./{EXTERNAL_PAGES_SCRIPT_PATH}\"></script><script src=\"./{OUTSIDE_LINKS_PATH}\"></script><script src=\"./{TEXTS_PATH}?languages={languages}\"></script>"
        ),
    )
}

/// A browser keeps a page out of quirks mode only if its doctype comes first,
/// after any byte order mark, whitespace and comments, so it is looked for only
/// there. The page must be ASCII-compatible.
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
        serve(FOLDER, "", &request, &PreferredLanguages::default(), found)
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
        let script = served("app.js", Some(b"go()"), None);
        assert_eq!(script.body().as_slice(), b"go()");
        let fragment = served("help.html", Some(b"<p>Ajuda</p>"), None);
        assert_eq!(fragment.body().as_slice(), b"<p>Ajuda</p>");
    }

    #[test]
    fn the_tools_page_has_the_apps_fetch_and_links_before_any_code_of_its_own() {
        let page = served(TOOL_PAGE_PATH, Some(b"<script>go()</script>"), None);
        let page = String::from_utf8(page.into_body()).unwrap();
        assert!(page.find(FETCH_PATH) < page.find("go()"));
        let fetch = served(FETCH_PATH, None, None);
        assert_eq!(fetch.body().as_slice(), FETCH.as_bytes());
        assert_eq!(fetch.headers()[header::CONTENT_TYPE], "text/javascript");
        assert!(page.find(OUTSIDE_LINKS_PATH) < page.find("go()"));
        let links = served(OUTSIDE_LINKS_PATH, None, None);
        assert_eq!(links.body().as_slice(), OUTSIDE_LINKS.as_bytes());
        assert_eq!(links.headers()[header::CONTENT_TYPE], "text/javascript");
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
    fn a_page_of_an_external_domain_may_show_that_domain_alone() {
        let page = external_page_response(
            "https://videos.example.org/embed?a=1&b=2",
            "https://videos.example.org",
        );
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(policy.starts_with("default-src 'none'; "), "{policy}");
        assert!(
            policy.contains("; frame-src https://videos.example.org; "),
            "{policy}"
        );
        let html = String::from_utf8(page.into_body()).unwrap();
        assert!(
            html.contains(r#"src="https://videos.example.org/embed?a=1&amp;b=2""#),
            "{html}"
        );
    }

    #[test]
    fn an_external_page_nobody_opened_is_not_found() {
        let missing = served("__external-pages/nope", None, None);
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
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

    #[test]
    fn the_page_asks_for_the_texts_of_whoever_looks_before_any_code_of_its_own() {
        let query = "readOnly=1&languages=ca-ES%2Cen%2C%22%3E%3Cb%3E";
        let preferred = preferred_languages(Some(query));
        assert_eq!(preferred, ["ca-ES", "en"].into_iter().collect());
        assert_eq!(preferred_languages(None), PreferredLanguages::default());

        let page = with_first_scripts(b"<script>go()</script>", &preferred);
        let page = String::from_utf8(page).unwrap();
        let texts = page.find("<script src=\"./__texts.js?languages=ca-ES,en\"></script>");
        assert!(texts.is_some() && texts < page.find("go()"));
    }

    #[test]
    fn the_texts_are_a_script_that_says_them() {
        let texts = ToolTexts {
            language: Some("ca".parse().unwrap()),
            name: "Cançoner".to_string(),
            messages: Default::default(),
        };
        let served = serve(
            FOLDER,
            "",
            &FolderRequest::parse(TEXTS_PATH).unwrap(),
            &PreferredLanguages::default(),
            Some(texts_file(&texts)),
        );
        assert_eq!(served.headers()[header::CONTENT_TYPE], "text/javascript");
        let script = String::from_utf8(served.into_body()).unwrap();
        let said = r#"window.toolTexts = {"language":"ca","name":"Cançoner","messages":{}};"#;
        assert!(script.starts_with(said), "{script}");
    }
}
