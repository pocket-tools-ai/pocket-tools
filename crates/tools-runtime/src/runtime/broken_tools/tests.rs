use tool::ToolError;

use super::*;
use crate::testing::{
    Device, MemRelay, add_item, break_installed, page_of, record, shopping_list, until, until_items,
};

const MANIFEST_OF_ANOTHER_APP: &str =
    r#"{ "name": "Compra", "icon": "icon.svg", "saidByAnOlderApp": true }"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_that_no_longer_compiles_is_broken_and_keeps_its_name_and_icon() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    marta.create(shopping_list()).await;
    assert_eq!(marta.tools.broken_tools().await, []);

    let broken = shopping_list().file("manifest.json", MANIFEST_OF_ANOTHER_APP);
    break_installed(&marta, compra, broken).await;

    let expected = BrokenTool {
        tool_id: compra,
        can_be_repaired: true,
    };
    assert_eq!(marta.tools.broken_tools().await, [expected]);
    let info = marta.tools.tool_info(compra).await.unwrap();
    assert_eq!(info.manifest.unwrap().name, "Compra");
    assert!(info.is_author);
    assert!(marta.tools.tool_icon(compra).await.is_some());
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_author_repairs_a_broken_tool_and_its_data_stays() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    add_item(&marta, compra, "pomes").await;
    marta.tools.close(compra).await;
    let broken = shopping_list().file("manifest.json", MANIFEST_OF_ANOTHER_APP);
    break_installed(&marta, compra, broken).await;
    assert!(marta.tools.open(compra).await.is_err());

    let repaired = shopping_list().ui("index.html", "<h1>Arreglada</h1>");
    marta
        .tools
        .publish_new_version(compra, repaired.bundle())
        .await
        .unwrap();

    assert_eq!(marta.tools.broken_tools().await, []);
    assert_eq!(page_of(&marta, compra).await, "<h1>Arreglada</h1>");
    until_items(&marta, compra, &[(marta.author(), "pomes")]).await;
    marta.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_tool_works_again_once_its_authors_repair_arrives() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let broken = shopping_list().file("manifest.json", MANIFEST_OF_ANOTHER_APP);
    let joans = joan.install_shared(marta.share(compra).await).await;
    let broken = break_installed(&marta, compra, broken).await;
    joan.run_unchecked(joans, &broken).await;
    assert_eq!(joan.tools.broken_tools().await.len(), 1);

    marta
        .tools
        .publish_new_version(compra, shopping_list().bundle())
        .await
        .unwrap();

    until("the repaired version reaches Joan", async || {
        joan.tools.fetch_change_requests_of_all_tools().await;
        joan.tools.broken_tools().await.is_empty().then_some(())
    })
    .await;
    assert_eq!(
        record(&joan, joans).bundle_hash,
        record(&marta, compra).bundle_hash
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_whose_rules_no_longer_compile_can_only_be_deleted() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let broken = shopping_list().validate("items", "add-item", "export function validate(op {");
    break_installed(&marta, compra, broken).await;

    let expected = BrokenTool {
        tool_id: compra,
        can_be_repaired: false,
    };
    assert_eq!(marta.tools.broken_tools().await, [expected]);
    assert!(matches!(
        marta.tools.tool_to_edit(compra).await,
        Err(ToolsRuntimeError::Tool(ToolError(_)))
    ));
    marta.tools.uninstall(compra).await.unwrap();
    marta.close().await;
}
