use tauri::http::{Response, StatusCode, Uri};
use tool::{PreferredLanguages, ToolTexts};
use tool_frame::external_page_response;
use tool_node::ShownBlob;

use crate::{
    editors::Editors,
    tool_folder_addresses::{Folder, FolderRequest, empty_response, folder_and_path, parse, serve},
};
use tools_runtime::ToolsRuntime;

pub async fn respond(tools: &ToolsRuntime, editors: &Editors, uri: &Uri) -> Response<Vec<u8>> {
    let Some((folder, request)) =
        folder_and_path(uri).and_then(|(folder, path)| parse(folder, path))
    else {
        return empty_response(StatusCode::NOT_FOUND);
    };
    if let (FolderRequest::ExternalPage(id), Folder::Tool(_) | Folder::DraftOfEditor(_)) =
        (&request, &folder)
        && let Some(page) = tools.external_page(id)
    {
        return external_page_response(&page.url, &page.source);
    }
    let preferred = tool_frame::preferred_languages(uri.query());
    let found = find(tools, editors, &folder, &request, &preferred).await;
    serve(&folder, &request, &preferred, found)
}

fn file(bytes: Vec<u8>) -> ShownBlob {
    ShownBlob { bytes, mime: None }
}

fn texts_file(texts: ToolTexts) -> ShownBlob {
    let tool_frame::FolderFile { bytes, mime } = tool_frame::texts_file(&texts);
    ShownBlob { bytes, mime }
}

async fn find(
    tools: &ToolsRuntime,
    editors: &Editors,
    folder: &Folder<'_>,
    request: &FolderRequest<'_>,
    preferred: &PreferredLanguages,
) -> Option<ShownBlob> {
    match (request, folder) {
        (
            FolderRequest::ToolApi
            | FolderRequest::ErrorReporter
            | FolderRequest::Fetch
            | FolderRequest::OutsideLinks
            | FolderRequest::ExternalPagesScript
            | FolderRequest::ExternalPage(_),
            _,
        )
        | (FolderRequest::Texts, Folder::Icon(_) | Folder::IconOfDraft(_))
        | (FolderRequest::Blob(_), Folder::Icon(_) | Folder::IconOfDraft(_)) => None,
        (FolderRequest::Texts, Folder::Tool(tool_id)) => {
            tools.tool_texts(*tool_id, preferred).await.map(texts_file)
        }
        (FolderRequest::Texts, Folder::DraftOfEditor(editor_id)) => {
            let texts = editors.get(editor_id).ok()?.draft_texts(preferred)?;
            Some(texts_file(texts))
        }
        (FolderRequest::Texts, Folder::RenderOfEditor(editor_id)) => {
            let editor = editors.get(editor_id).ok()?;
            editor.rendered_texts(preferred).await.map(texts_file)
        }
        (FolderRequest::File(_), Folder::Icon(tool_id)) => {
            tools.tool_icon(*tool_id).await.map(file)
        }
        (FolderRequest::Blob(hash), Folder::Tool(tool_id)) => tools.tool_blob(*tool_id, hash).await,
        (
            FolderRequest::Blob(hash),
            Folder::DraftOfEditor(editor_id) | Folder::RenderOfEditor(editor_id),
        ) => {
            let editor = editors.get(editor_id).ok()?;
            if let Some(stored) = editor.draft_blob(hash).await {
                return Some(stored);
            }
            // The copy of the tool's data names blobs that only the tool itself keeps.
            let tool_id = editor.installed_tool_id()?;
            tools.tool_blob(tool_id, hash).await
        }
        (FolderRequest::File(path), Folder::Tool(tool_id)) => {
            tools.tool_file(*tool_id, path).await.map(file)
        }
        (FolderRequest::File(_), Folder::IconOfDraft(editor_id)) => {
            editors.get(editor_id).ok()?.draft_icon()
        }
        (FolderRequest::File(path), Folder::DraftOfEditor(editor_id)) => {
            editors.get(editor_id).ok()?.draft_file(path).map(file)
        }
        (FolderRequest::File(path), Folder::RenderOfEditor(editor_id)) => editors
            .get(editor_id)
            .ok()?
            .rendered_file(path)
            .await
            .map(file),
    }
}

#[cfg(feature = "e2e-tests")]
pub async fn respond_in_app_origin(app: &tauri::AppHandle, uri: &Uri) -> Response<Vec<u8>> {
    use tauri::{Manager, http::header};
    let uri_path = uri.path();
    if uri_path.starts_with("/__tools/") {
        return respond(&app.state::<ToolsRuntime>(), &app.state::<Editors>(), uri).await;
    }
    // Taking over the app's scheme takes over Tauri's serving of its files.
    let Some(asset) = app.asset_resolver().get(uri_path.to_string()) else {
        return empty_response(StatusCode::NOT_FOUND);
    };
    let mut response = Response::builder().header(header::CONTENT_TYPE, asset.mime_type);
    if let Some(csp) = asset.csp_header {
        response = response.header(header::CONTENT_SECURITY_POLICY, csp);
    }
    response
        .body(asset.bytes)
        .expect("an asset's headers and bytes make a response")
}

#[cfg(test)]
mod tests {
    use tauri::http::header;
    use tool::{BlobHash, ToolId};

    use super::*;
    use tools_runtime::testing::{Device, MemRelay, shopping_list};

    async fn with_tool() -> (Device, ToolId) {
        let device = Device::new(&MemRelay::default()).await;
        let compra = device.create(shopping_list()).await;
        (device, compra)
    }

    async fn respond(device: &Device, folder: Folder<'_>, path: &str) -> Response<Vec<u8>> {
        let uri = format!("{}{path}", folder.url()).parse().unwrap();
        super::respond(&device.tools, &Editors::default(), &uri).await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn shows_a_page_of_another_domain_once_it_is_open() {
        let device = Device::new(&MemRelay::default()).await;
        let songbook = shopping_list().external_domains(&["videos.example.org"]);
        let songs = device.create(songbook).await;
        let videos = ["videos.example.org".parse().unwrap()];
        let opened = device
            .tools
            .open_external_page(songs, "https://videos.example.org/song", &videos)
            .await
            .unwrap();
        let path = format!("__external-pages/{}", opened.as_str());

        let page = respond(&device, Folder::Tool(songs), &path).await;
        assert_eq!(page.status(), StatusCode::OK);
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.contains("frame-src https://videos.example.org;"),
            "{policy}"
        );
        let unopened = respond(&device, Folder::Tool(songs), "__external-pages/a").await;
        assert_eq!(unopened.status(), StatusCode::NOT_FOUND);
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serves_the_files_of_a_tools_page_and_no_others() {
        let (device, compra) = with_tool().await;
        let response = respond(&device, Folder::Tool(compra), "index.html").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.body(),
            &tool_frame::with_first_scripts(b"<h1>Hola</h1>", &PreferredLanguages::default())
        );
        for path in ["rules/topics/items/topic.json", "genesis.json", "icon.svg"] {
            let elsewhere = respond(&device, Folder::Tool(compra), path).await;
            assert_eq!(elsewhere.status(), StatusCode::NOT_FOUND);
        }
        let icon = respond(&device, Folder::Icon(compra), "icon.svg").await;
        assert_eq!(icon.body().as_slice(), b"<svg/>");
        assert_eq!(icon.headers()["content-type"], "image/svg+xml");
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_missing_file_tool_or_editor_is_not_found() {
        let (device, compra) = with_tool().await;
        let response = respond(&device, Folder::Tool(compra), "nope.js").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let not_installed = ToolId::of(b"some other tool");
        let no_tool = respond(&device, Folder::Tool(not_installed), "index.html").await;
        assert_eq!(no_tool.status(), StatusCode::NOT_FOUND);
        let no_render = respond(&device, Folder::RenderOfEditor("some-editor"), "index.html").await;
        assert_eq!(no_render.status(), StatusCode::NOT_FOUND);
        let blob = BlobHash::of(b"a picture");
        let no_editor = respond(
            &device,
            Folder::DraftOfEditor("some-editor"),
            &format!("__blobs/{blob}"),
        )
        .await;
        assert_eq!(no_editor.status(), StatusCode::NOT_FOUND);
        device.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serves_a_tools_blobs_as_they_were_stored() {
        let (device, compra) = with_tool().await;
        let node = device.tools.open(compra).await.unwrap();
        let picture = node
            .store_blob(b"a picture".to_vec(), "image/png", None)
            .await
            .unwrap();
        let shown = respond(&device, Folder::Tool(compra), &format!("__blobs/{picture}")).await;
        assert_eq!(shown.body().as_slice(), b"a picture");
        assert_eq!(shown.headers()[header::CONTENT_TYPE], "image/png");
        let elsewhere = BlobHash::of(b"elsewhere");
        let missing = respond(
            &device,
            Folder::Tool(compra),
            &format!("__blobs/{elsewhere}"),
        )
        .await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        device.close().await;
    }
}
