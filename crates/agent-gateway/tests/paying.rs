mod common;

use std::sync::{Arc, Mutex};

use agent_gateway::router;
use axum::http::StatusCode;
use common::{
    DESKTOP_CLIENT_ID, Ledger, Provider, Signer, buy, free_coding_config, paying, post_as,
    post_json, said, serve, sign_in,
};
use serde_json::{Value, json};
use tool_editor::{EditorError, GatewayModel, Message, Model, ModelError, Request};

/// A gateway whose coding model is `provider`, for whoever signs in, with
/// their plans' credits in `ledger`.
async fn gateway(provider: &Provider, ledger: &Ledger) -> String {
    let mut config = free_coding_config(provider).await;
    config.paying = Some(paying(ledger).await);
    config.other_calls = common::UNHURRIED;
    serve(router(config)).await
}

/// A coding call as whoever this session is for: how it went, and why.
async fn call(gateway: &str, session: Option<&str>) -> (StatusCode, Value) {
    let asked = json!({ "messages": [{ "role": "user", "content": "Hola" }] });
    let (status, answer) = post_as(&format!("{gateway}/coding/messages"), session, &asked).await;
    (status, answer["error"].clone())
}

#[tokio::test]
async fn a_call_nobody_pays_for_never_reaches_the_model() {
    let (provider, google, ledger) = (Provider::default(), Signer::google(), Ledger::default());
    let gateway = gateway(&provider, &ledger).await;

    let sign_in_first = (StatusCode::UNAUTHORIZED, json!("sign in first"));
    assert_eq!(call(&gateway, None).await, sign_in_first);
    assert_eq!(call(&gateway, Some("not a session")).await, sign_in_first);
    // Google's own token is not a session: it is what one is had with.
    assert_eq!(
        call(&gateway, Some(&google.token("maria"))).await,
        sign_in_first
    );

    // Signed in, without a plan.
    let maria = sign_in(&gateway, &google, "maria").await;
    assert_eq!(
        call(&gateway, Some(&maria)).await.0,
        StatusCode::PAYMENT_REQUIRED
    );

    assert!(provider.calls().is_empty());
}

#[tokio::test]
async fn signing_in_takes_a_token_google_or_apple_signed_for_this_app() {
    let (provider, google, ledger) = (Provider::default(), Signer::google(), Ledger::default());
    let gateway = gateway(&provider, &ledger).await;
    let signing_in = async |provider: &str, token: String| {
        let who = json!({ "provider": provider, "token": token });
        post_json(&format!("{gateway}/session"), &who).await.0
    };
    let refused = StatusCode::UNAUTHORIZED;

    // Signed by somebody else, for another app, by another issuer, or
    // long ago.
    let token = Signer::impostor().token("maria");
    assert_eq!(signing_in("google", token).await, refused);
    let token = google.token_with("maria", json!({ "aud": "another-app" }));
    assert_eq!(signing_in("google", token).await, refused);
    let token = google.token_with("maria", json!({ "iss": "https://accounts.example.com" }));
    assert_eq!(signing_in("google", token).await, refused);
    let token = google.token_with("maria", json!({ "exp": 1_700_000_000 }));
    assert_eq!(signing_in("google", token).await, refused);
    assert_eq!(signing_in("somebody", google.token("maria")).await, refused);
    // What Apple signed is not what Google signed.
    let apple = Signer::apple();
    assert_eq!(signing_in("google", apple.token("maria")).await, refused);
    assert_eq!(signing_in("apple", google.token("maria")).await, refused);

    let signed_in = StatusCode::OK;
    assert_eq!(signing_in("google", google.token("maria")).await, signed_in);
    assert_eq!(signing_in("apple", apple.token("maria")).await, signed_in);
    // On a computer, Google signs for the app's desktop client.
    let on_a_computer = json!({ "aud": DESKTOP_CLIENT_ID });
    let token = google.token_with("maria", on_a_computer);
    assert_eq!(signing_in("google", token).await, signed_in);
}

#[tokio::test]
async fn a_plan_handed_over_pays_for_each_answer_of_whoever_bought_it() {
    // An answer that read 1000 tokens and wrote 100 costs 0.3 cents.
    let answer = || said(json!([{ "type": "text", "text": "Fet" }]), 1000, 100);
    let provider = Provider::answering(vec![answer(), answer()]);
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(500));
    let gateway = gateway(&provider, &ledger).await;
    let maria = sign_in(&gateway, &google, "maria").await;

    // A plan is handed over by whoever is signed in, from a store the
    // gateway passes purchases on for.
    let plan = json!({ "platform": "android", "token": "token-1", "product": "plan_monthly" });
    let purchases = format!("{gateway}/purchases");
    assert_eq!(
        post_as(&purchases, None, &plan).await.0,
        StatusCode::UNAUTHORIZED
    );
    let elsewhere = json!({ "platform": "ios", "token": "token-1" });
    assert_eq!(
        post_as(&purchases, Some(&maria), &elsewhere).await.0,
        StatusCode::BAD_REQUEST
    );
    assert!(ledger.purchases.lock().unwrap().is_empty());

    assert_eq!(
        buy(&gateway, &maria, "token-1").await,
        StatusCode::NO_CONTENT
    );

    // RevenueCat is told with the key of the app in that store, under an
    // account that gives nobody away.
    let account = ledger.customer();
    assert_eq!(account.len(), 64);
    let handed = ledger.purchases.lock().unwrap().clone();
    assert_eq!(
        handed[0].headers["authorization"],
        "Bearer the-google-app-key"
    );
    assert_eq!(handed[0].headers["x-platform"], "android");
    assert_eq!(
        handed[0].body,
        json!({ "app_user_id": account, "fetch_token": "token-1", "product_id": "plan_monthly" })
    );

    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&account), Some(470));
    // The session stays at the gateway.
    assert!(!provider.calls()[0].headers.contains_key("authorization"));

    // Signed in again, on another phone: the same account, the same credits.
    let again = sign_in(&gateway, &google, "maria").await;
    assert_eq!(call(&gateway, Some(&again)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&account), Some(440));
    // Anybody else has none, and neither does the Maria Apple knows: with
    // nothing kept, nothing says the two are one.
    for (signer, who) in [(&google, "joan"), (&Signer::apple(), "maria")] {
        let other = sign_in(&gateway, signer, who).await;
        let went = call(&gateway, Some(&other)).await.0;
        assert_eq!(went, StatusCode::PAYMENT_REQUIRED);
    }
}

#[tokio::test]
async fn credits_end_with_the_call_that_uses_them_up() {
    let answer = || said(json!([]), 1000, 100);
    let provider = Provider::answering(vec![answer(), answer()]);
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(40));
    let gateway = gateway(&provider, &ledger).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(10));

    // The second costs more than is left: it is answered, and takes it all.
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(0));

    assert_eq!(
        call(&gateway, Some(&maria)).await.0,
        StatusCode::PAYMENT_REQUIRED
    );
    assert_eq!(provider.calls().len(), 2);
}

#[tokio::test]
async fn a_plan_pays_for_one_call_at_a_time() {
    // Calls are paid for once they are made: side by side, they would all
    // be let in on the last credit.
    let provider = Provider::answering(vec![said(json!([]), 1000, 100)]);
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(40));
    let gateway = gateway(&provider, &ledger).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    let (one, other) = tokio::join!(call(&gateway, Some(&maria)), call(&gateway, Some(&maria)));

    let mut went = [one.0, other.0];
    went.sort();
    assert_eq!(went, [StatusCode::OK, StatusCode::TOO_MANY_REQUESTS]);
    assert_eq!(ledger.credits(&ledger.customer()), Some(10));
}

#[tokio::test]
async fn what_the_provider_refuses_the_gateway_for_is_not_the_phones_doing() {
    // Its key is wrong, or its bill unpaid: the phone must not take that
    // for being signed out, or for having no plan.
    let refusal = |status| {
        (
            status,
            json!({ "type": "error", "error": { "message": "no" } }),
        )
    };
    let provider = Provider::answering(vec![
        refusal(StatusCode::UNAUTHORIZED),
        refusal(StatusCode::PAYMENT_REQUIRED),
    ]);
    let gateway = serve(router(free_coding_config(&provider).await)).await;

    assert_eq!(call(&gateway, None).await.0, StatusCode::BAD_GATEWAY);
    assert_eq!(call(&gateway, None).await.0, StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn the_agents_model_brings_the_session_and_knows_why_a_call_is_refused() {
    let provider = Provider::answering(vec![said(
        json!([{ "type": "text", "text": "Fet" }]),
        1000,
        100,
    )]);
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(500));
    let gateway = gateway(&provider, &ledger).await;
    let ask = async |session: Option<String>| {
        let model = GatewayModel::new(&gateway, Arc::new(Mutex::new(session)));
        let messages = [Message::user("Hola")];
        let request = Request {
            system: "You change a tool.",
            tools: &[],
            messages: &messages,
        };
        model.respond(request).await
    };

    assert_eq!(ask(None).await, Err(ModelError::SignedOut));
    let maria = sign_in(&gateway, &google, "maria").await;
    assert_eq!(ask(Some(maria.clone())).await, Err(ModelError::Unpaid));
    buy(&gateway, &maria, "token-1").await;
    assert!(ask(Some(maria)).await.is_ok());
    assert_eq!(ledger.credits(&ledger.customer()), Some(470));

    // The words the interface asks to sign in, and offers the plan, at.
    assert_eq!(
        EditorError::from(ModelError::SignedOut).to_string(),
        "signed-out"
    );
    assert_eq!(EditorError::from(ModelError::Unpaid).to_string(), "unpaid");
}

#[tokio::test]
async fn while_revenuecat_is_down_no_call_is_served() {
    let answer = || said(json!([]), 1000, 100);
    let provider = Provider::answering(vec![answer(), answer(), answer()]);
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1000));
    let gateway = gateway(&provider, &ledger).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    let left = ledger.credits(&ledger.customer());

    // The call under way when it goes down is answered, and goes unpaid:
    // what it cost is only known once it is made.
    ledger.go_down();
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), left);

    // From then on nothing reaches the model.
    assert_eq!(
        call(&gateway, Some(&maria)).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(provider.calls().len(), 2);

    ledger.come_back_up();
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(provider.calls().len(), 3);
}
