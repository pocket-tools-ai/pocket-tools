//! Between devices that only meet through a mailbox: someone clones a tool
//! they have, and the clone is a tool of their own from then on.

use crate::tools::{
    EditOutcome,
    test_device::{
        Device, add_item, bundle, file_of, items, mailbox, record, restyled, shopping_list,
        until_items,
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn a_clone_is_a_tool_of_ones_own_that_starts_empty() {
    let (_mailbox, url) = mailbox().await;
    let marta = Device::new(&url).await;
    let joan = Device::new(&url).await;
    let pere = Device::new(&url).await;
    let compra = marta.create(shopping_list("Compra")).await;
    let joans = joan.install_link(&marta.share(&compra).await).await;
    add_item(&marta, &compra, "pomes").await;
    add_item(&joan, &joans, "pa").await;
    let (martas_key, joans_key) = (marta.author(), joan.author());
    let both = [(martas_key.as_str(), "pomes"), (joans_key.as_str(), "pa")];
    until_items(&joan, &joans, &both).await;
    joan.tools.close(&joans).await;
    let original = record(&joan, &joans);

    let clone = joan
        .tools
        .clone_tool(&joans, "  La meva compra ")
        .await
        .unwrap();
    assert_ne!(clone, joans);
    let cloned = joan.tools.get(&clone).await.unwrap();
    assert_eq!(cloned.manifest.name, "La meva compra");
    assert_eq!(
        file_of(&joan, &clone, "index.html").await,
        file_of(&joan, &joans, "index.html").await
    );
    // It is Joan's, in a network of its own, and points back at Marta's.
    let genesis = cloned.genesis().unwrap();
    assert_eq!(genesis.author, joans_key);
    assert_eq!(genesis.cloned_from.as_ref(), Some(&original.network_id));
    let its_record = record(&joan, &clone);
    assert_ne!(its_record.network_id, original.network_id);
    assert!(!its_record.shared);

    // Nothing of the original's data comes with it.
    assert!(items(&joan, &clone).await.is_empty());

    // The original is as it was, and nothing went back to it.
    assert_eq!(record(&joan, &joans), original);
    until_items(&joan, &joans, &both).await;
    joan.tools.close(&joans).await;

    // From then on it is a tool like any other: Joan writes in it,
    // publishes versions of it and shares it.
    add_item(&joan, &clone, "sal").await;
    joan.tools.close(&clone).await;
    let published = joan
        .tools
        .edit(&clone, bundle(restyled("La meva compra")), "")
        .await
        .unwrap();
    assert!(matches!(published, EditOutcome::Published { .. }));
    let peres = pere.install_link(&joan.share(&clone).await).await;
    assert_eq!(
        file_of(&pere, &peres, "index.html").await,
        "<h1>Llista</h1>"
    );
    until_items(&pere, &peres, &[(joans_key.as_str(), "sal")]).await;

    // An empty name is no name.
    assert!(joan.tools.clone_tool(&joans, "   ").await.is_err());
    marta.close().await;
    joan.close().await;
    pere.close().await;
}
