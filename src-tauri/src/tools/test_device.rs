//! Devices for tests: each with its own folder, personal space, registry,
//! blobs and tools, all reaching one mailbox server running in the test.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use tool::{Tool, ToolBundle};
use tool_registry::Registry;

use super::{PendingInstall, Tools, ToolsParts, write};
use crate::{app_node::AppNode, blobs::Blobs, filesystem::FileSystem, sharing::Sharing};

/// The files of a small shopping list: `add-item` needs some text, and
/// `remove-item` must name an item that exists.
pub fn shopping_list(name: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = format!(r#"{{ "name": "{name}", "icon": "icon.svg" }}"#);
    [
        ("manifest.json", manifest.as_str()),
        ("icon.svg", "<svg/>"),
        ("index.html", "<h1>Hola</h1>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"] }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        (
            "topics/items/ops/remove-item/schema.json",
            r#"{ "type": "object", "required": ["item"] }"#,
        ),
        (
            "topics/items/ops/remove-item/validate.js",
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }",
        ),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

pub fn compile(files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files).unwrap().compile().unwrap()
}

/// A small tool written into the tools folder, as if installed, without a
/// record or a topic.
pub(crate) fn installed_for_tests(files: &FileSystem, name: &str) -> String {
    write(files, &compile(shopping_list(name))).unwrap()
}

/// A mailbox server for the test, at the URL it gives.
pub async fn mailbox() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let db_path = dir.path().join("mailbox.redb");
    tokio::spawn(async move {
        let served = mailbox_server::spawn_server(
            db_path,
            listener,
            *dashchat_utils::NETWORK_ID,
            None,
            std::future::pending(),
        )
        .await;
        served.is_ok()
    });
    // Up once it answers.
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{url}/health")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    (dir, url)
}

pub struct Device {
    _folder: tempfile::TempDir,
    pub files: FileSystem,
    pub node: Arc<AppNode>,
    pub registry: Arc<Registry>,
    pub tools: Tools,
}

impl Device {
    pub async fn new(mailbox_url: &str) -> Device {
        let (folder, files) = FileSystem::temporary();
        let node = Arc::new(
            AppNode::open(files.credentials().unwrap(), &files.node_dir().unwrap())
                .await
                .unwrap(),
        );
        let blobs = Blobs::open(&files.blob_store_dir()).await.unwrap();
        let sharing = Sharing::new(
            node.endpoint().await.unwrap(),
            blobs.clone(),
            Some(mailbox_url.to_string()),
        );
        let registry = Arc::new(
            Registry::open(files.credentials().unwrap(), &files.registry_dir().unwrap())
                .await
                .unwrap(),
        );
        registry.connect_mailbox(mailbox_url).await;
        let tools = Tools::new(ToolsParts {
            files: files.clone(),
            blobs,
            node: node.clone(),
            registry: registry.clone(),
            sharing,
            mailbox_url: Some(mailbox_url.to_string()),
            deliver_ephemeral: Arc::new(|_, _| {}),
        });
        tools.start().await;
        Device {
            _folder: folder,
            files,
            node,
            registry,
            tools,
        }
    }

    /// This device's key: the author of what it signs.
    pub fn author(&self) -> String {
        self.registry.author()
    }

    /// Installs a tool from its files, as if from a tool file: it becomes
    /// this device's.
    pub async fn create(&self, files: BTreeMap<String, Vec<u8>>) -> String {
        self.tools
            .install(PendingInstall::from_file(compile(files)))
            .await
            .unwrap()
    }

    /// Installs the tool a link names.
    pub async fn install_link(&self, link: &str) -> String {
        let key = crate::links::key_in(link).unwrap();
        let pending = self.tools.check_link(&key).await.unwrap().unwrap();
        self.tools.install(pending).await.unwrap()
    }

    pub async fn close(&self) {
        for record in self.tools.recorded() {
            self.tools.close(&record.tool_id).await;
        }
        self.registry.close().await;
        self.node.close().await;
    }
}
