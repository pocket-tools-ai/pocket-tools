//! Between devices that only meet through a mailbox: only the tool's author
//! edits it, and anyone else clones it to have one of their own.

use crate::tools::{
    ToolsError,
    test_device::{
        Device, add_item, bundle, file_of, mailbox, record, restyled, shopping_list, until_items,
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn only_the_author_edits_a_tool() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    let before = record(&joan, &joans);

    let edited = joan.tools.edit(&joans, bundle(restyled("Compra"))).await;
    assert!(matches!(edited, Err(ToolsError::Refused(_))), "{edited:?}");
    assert_eq!(record(&joan, &joans), before);
    assert!(!joan.tools.status(&joans).await.unwrap().author);
    assert!(marta.tools.status(&compra).await.unwrap().author);
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_authors_edit_of_an_open_tool_applies_at_once() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    add_item(&marta, &compra, "pomes").await;

    marta
        .tools
        .edit(&compra, bundle(restyled("Compra")))
        .await
        .unwrap();
    assert_eq!(
        file_of(&marta, &compra, "index.html").await,
        "<h1>Llista</h1>"
    );
    add_item(&marta, &compra, "pa").await;
    let martas_key = marta.author();
    let both = [(martas_key.as_str(), "pomes"), (martas_key.as_str(), "pa")];
    until_items(&marta, &compra, &both).await;
    marta.close().await;
}
