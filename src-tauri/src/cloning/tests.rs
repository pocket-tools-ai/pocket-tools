//! Between devices that only meet through a relay: someone clones a tool
//! they have, and the clone is a tool of their own from then on.

use super::clone_tool;
use tools_runtime::testing::{
    Device, MemRelay, add_item, page_of, read_items, record, restyled, shopping_list, until_items,
};

#[tokio::test(flavor = "multi_thread")]
async fn a_clone_is_a_tool_of_ones_own_that_starts_empty() {
    let relay = MemRelay::default();
    let marta = Device::new(&relay).await;
    let joan = Device::new(&relay).await;
    let pere = Device::new(&relay).await;
    let compra = marta.create(shopping_list()).await;
    let joans = joan.install_shared(marta.share(compra).await).await;
    add_item(&marta, compra, "pomes").await;
    add_item(&joan, joans, "pa").await;
    let (martas_key, joans_key) = (marta.author(), joan.author());
    let both = [(martas_key, "pomes"), (joans_key, "pa")];
    until_items(&joan, joans, &both).await;
    joan.tools.close(joans).await;
    let original = record(&joan, joans);

    let clone = clone_tool(&joan.tools, joans, "  La meva compra ")
        .await
        .unwrap();
    assert_ne!(clone, joans);
    let cloned = joan.tools.compiled_tool(clone).await.unwrap();
    assert_eq!(
        joan.tools.compiled_tool(clone).await.unwrap().name(),
        "La meva compra"
    );
    assert_eq!(page_of(&joan, clone).await, page_of(&joan, joans).await);
    // It is Joan's, in a network of its own.
    assert_eq!(cloned.genesis().author, joans_key);
    let its_record = record(&joan, clone);
    assert_ne!(its_record.tool_id, original.tool_id);

    // Nothing of the original's data comes with it.
    assert!(read_items(&joan, clone).await.is_empty());

    // The original is as it was, and nothing went back to it.
    assert_eq!(record(&joan, joans), original);
    until_items(&joan, joans, &both).await;
    joan.tools.close(joans).await;

    // From then on it is a tool like any other: Joan writes in it,
    // publishes versions of it and shares it.
    add_item(&joan, clone, "sal").await;
    joan.tools.close(clone).await;
    joan.tools
        .publish_new_version(clone, restyled().bundle())
        .await
        .unwrap();
    let peres = pere.install_shared(joan.share(clone).await).await;
    assert_eq!(page_of(&pere, peres).await, "<h1>Llista</h1>");
    until_items(&pere, peres, &[(joans_key, "sal")]).await;

    // An empty name is no name.
    assert!(clone_tool(&joan.tools, joans, "   ").await.is_err());
    marta.close().await;
    joan.close().await;
    pere.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clone_of_a_tool_with_a_letter_has_the_letter_of_its_own_name() {
    let marta = Device::new(&MemRelay::default()).await;
    let blank = marta
        .tools
        .add_genesis_by_this_device(tool_editor::blank_tool_files("Compra"))
        .unwrap();
    let compra = marta.tools.create_tool(blank).await.unwrap();
    let mercat = clone_tool(&marta.tools, compra, "Mercat").await.unwrap();
    let mercat = marta.tools.compiled_tool(mercat).await.unwrap();
    assert!(mercat.icon().as_str().contains(">M</text>"));
    marta.close().await;
}
