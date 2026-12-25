//! E4: another tool asks about the list written on someone else's phone,
//! through the real app template, its query and the models.
//! Needs the models: LOCAL_AI_MODELS=<dir with the GGUFs> (skipped without).

use std::{path::Path, sync::Arc};

use local_ai::{Calculator, Embedder, Engine, Filled, Filler, GrammarEngine, InstalledTool, Permissions, Query};
use serde_json::{Map, Value, json};
use tool::{Author, GenesisNonce, Tool, ToolBundle};
use tool_editor::Template;
use tool_node::{
    Credentials, ToolNode, ToolNodeConfig,
    testing::{MemRelay, ops_in, until},
};

fn app_tool(author: Author) -> Arc<Tool> {
    let tool = ToolBundle::new(Template::App.files())
        .unwrap()
        .made_by(author, GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    Arc::new(tool)
}

async fn open(
    dir: &Path,
    credentials: &Credentials,
    author: &Credentials,
    relay: &MemRelay,
) -> ToolNode {
    let author = tool_node::author(&author.verifying_key());
    let tool = app_tool(author);
    let rules = tool.rules_hash();
    let blobs = tool_node::Blobs::open(&dir.join("blobs")).await.unwrap();
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs.keep_running(tool.network_id(), bundle).await.unwrap();
    let node = ToolNode::open(ToolNodeConfig {
        tool,
        credentials: credentials.clone(),
        blobs,
        relays: Some(relay.relays()),
        iroh_relay: None,
        dir: dir.to_path_buf(),
    })
    .await
    .unwrap();
    if node.author() == author && node.versions().list_versions().unwrap().is_empty() {
        node.versions()
            .publish_version(bundle, rules, None)
            .await
            .unwrap();
    }
    node
}

/// A tool's node as the engine sees it: its queries run over its topics
/// without a key, each in the order the tool's screens get them.
struct Installed<'a>(&'a ToolNode);

impl InstalledTool for Installed<'_> {
    fn name(&self) -> String {
        "La meva llista".to_string()
    }

    fn queries(&self) -> Vec<Query> {
        self.0
            .tool()
            .queries()
            .into_iter()
            .map(|q| q.unwrap())
            .map(|q| Query {
                tool: String::new(),
                name: q.name,
                description: q.description,
            })
            .collect()
    }

    fn run(&self, name: &str) -> anyhow::Result<Value> {
        let tool = self.0.tool();
        let query = tool
            .queries()
            .into_iter()
            .map(|q| q.unwrap())
            .find(|q| q.name == name)
            .unwrap();
        let mut topics = Map::new();
        // The app template has one topic without a key.
        let mut ops = ops_in(self.0, tool.topic_id("items", "")?);
        ops.sort_by(|a, b| {
            a.timestamp
                .cmp(&b.timestamp)
                .then(a.hash.to_string().cmp(&b.hash.to_string()))
        });
        topics.insert("items".to_string(), serde_json::to_value(ops)?);
        Ok(query.run(&topics)?)
    }
}

/// Another tool, with data that has nothing to do with the question.
struct Diary;

impl InstalledTool for Diary {
    fn name(&self) -> String {
        "Diari personal".to_string()
    }
    fn queries(&self) -> Vec<Query> {
        vec![Query {
            tool: String::new(),
            name: "entrades_diari".into(),
            description:
                "Entrades del diari: data, estat d'ànim i el text del que vaig fer i sentir.".into(),
        }]
    }
    fn run(&self, _: &str) -> anyhow::Result<Value> {
        Ok(json!([{ "data": "2026-12-20", "anim": "content", "text": "Mercat de Nadal." }]))
    }
}

#[derive(Default)]
struct Person {
    asked: Vec<String>,
}

impl Permissions for Person {
    fn allow(&mut self, asker: &str, tool: &str, query: &Query) -> bool {
        self.asked.push(format!(
            "{asker} vol veure de {tool}: {}",
            query.description
        ));
        tool == "La meva llista"
    }
}

#[test]
fn the_app_template_offers_its_list_as_a_query() {
    let queries: Vec<_> = app_tool(Author::stand_in("marta")).queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(queries[0].as_ref().unwrap().name, "elements_de_la_llista");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_on_joans_phone_asks_what_is_left_on_the_list_marta_wrote() {
    let Some(models) = std::env::var_os("LOCAL_AI_MODELS") else {
        eprintln!("skipped: LOCAL_AI_MODELS is not set");
        return;
    };
    let models = Path::new(&models);
    let relay = MemRelay::default();
    let (martas_dir, joans_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let martas = Credentials::generate();
    let marta = open(martas_dir.path(), &martas, &martas, &relay).await;
    let joan = open(joans_dir.path(), &Credentials::generate(), &martas, &relay).await;

    let items = marta.topic("items", "").await.unwrap();
    items
        .publish("set-name", json!({ "name": "Marta" }), Vec::new())
        .await
        .unwrap();
    for text in ["pomes", "llet", "ous", "torrons"] {
        items
            .publish("add-item", json!({ "text": text }), Vec::new())
            .await
            .unwrap();
    }
    let llet = ops_in(&marta, items.id())
        .into_iter()
        .find(|op| op.written.payload == json!({ "text": "llet" }))
        .unwrap();
    items
        .publish(
            "check-item",
            json!({ "item": llet.hash, "done": true }),
            Vec::new(),
        )
        .await
        .unwrap();
    let joans_items = joan.topic("items", "").await.unwrap();
    until("Joan has Marta's list", async || {
        (ops_in(&joan, joans_items.id()).len() == 6).then_some(())
    })
    .await;

    let mut engine = Engine {
        embedder: Embedder::load(&models.join("e5-small-twinsuns-q8_0.gguf"), 8).unwrap(),
        filler: Filler::load(
            &models
                .join(std::env::var("LOCAL_AI_FILLER").unwrap_or("fg-eines-v1-Q8_0.gguf".into())),
            8,
        )
        .unwrap(),
        tools_considered: 4,
    };
    if let Some(calculator) = std::env::var("LOCAL_AI_CALCULATOR").ok().and_then(|c| Calculator::named(&c)) {
        engine.filler.calculator = calculator;
    }
    if std::env::var("LOCAL_AI_GRAMMAR").as_deref() == Ok("llguidance") {
        engine.filler.engine = GrammarEngine::Llguidance;
    }
    let list = Installed(&joan);
    let mut person = Person::default();
    let schema = json!({ "type": "object", "properties": { "pendents": { "type": "array", "items": { "type": "string" } } }, "required": ["pendents"] });
    let (filled, asked) = engine
        .ask(
            "Sopars",
            "dilluns 21 de desembre de 2026",
            "2026-12-21",
            "Què queda per comprar de la llista?",
            &schema,
            &[&list as &dyn InstalledTool, &Diary],
            &mut person,
        )
        .unwrap();
    eprintln!("{asked:#?}\n{:#?}\n{filled:?}", person.asked);

    assert_eq!(asked.considered[0], "La meva llista");
    assert_eq!(
        person.asked,
        [
            "Sopars vol veure de La meva llista: Els elements de la llista: el text, si ja estan fets i qui els ha afegit."
        ]
    );
    let Filled::Answer(answer) = filled else {
        panic!("no answer: {filled:?}")
    };
    let mut left: Vec<&str> = answer["pendents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["ous", "pomes", "torrons"]);
    marta.close().await;
    joan.close().await;
}
