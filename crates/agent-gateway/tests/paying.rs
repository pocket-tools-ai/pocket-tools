mod common;

use std::{sync::atomic::Ordering, time::Duration};

use agent_gateway::router;
use axum::http::StatusCode;
use common::{
    DESKTOP_CLIENT_ID, Ledger, Provider, RENEWS_AT, Signer, buy, coding_call, free_coding_config,
    get_as, payment_config, post_as, post_json, said, serve, sign_in,
};
use futures_util::StreamExt;
use serde_json::{Value, json};

/// A gateway whose coding model is `provider`, for whoever signs in, with
/// their plans' credits in `ledger`.
async fn gateway(provider: &Provider, ledger: &Ledger) -> String {
    let mut config = free_coding_config(provider).await;
    config.payment = Some(payment_config(ledger).await);
    config.other_calls = common::UNHURRIED;
    serve(router(config)).await
}

fn hola() -> Value {
    json!({ "messages": [{ "role": "user", "content": "Hola" }] })
}

/// A coding call as whoever this session is for, read to its end: how it
/// went, and the refusal it was, if it was one.
async fn call(gateway: &str, session: Option<&str>) -> (StatusCode, Value) {
    let (status, answer) = coding_call(gateway, session, &hola()).await;
    (status, serde_json::from_str(&answer).unwrap_or_default())
}

/// A refusal of the gateway's, as it answers it.
fn gateway_refusal(error: &str, kind: &str) -> Value {
    json!({ "error": error, "kind": kind })
}

/// What each call the model was asked let it write.
fn max_tokens(provider: &Provider) -> Vec<u64> {
    let calls = provider.calls();
    let asked = calls.iter().map(|call| call.body["max_tokens"].as_u64());
    asked.map(Option::unwrap).collect()
}

/// The most a call saying "Hola" may cost, for the 32,000 tokens it may
/// write: 3,200 credits, and less than two for what it reads.
const A_WHOLE_CALL: i64 = 3_202;

#[tokio::test]
async fn a_call_nobody_pays_for_never_reaches_the_model() {
    let (provider, google, ledger) = (Provider::default(), Signer::google(), Ledger::default());
    let gateway = gateway(&provider, &ledger).await;

    let sign_in_first = (
        StatusCode::UNAUTHORIZED,
        gateway_refusal("sign in first", "signed_out"),
    );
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
async fn a_refusal_tells_the_messages_apis_clients_not_to_ask_again() {
    let (provider, ledger) = (Provider::default(), Ledger::default());
    let gateway = gateway(&provider, &ledger).await;

    let refused = reqwest::Client::new()
        .post(format!("{gateway}/v1/messages?beta=true"))
        .json(&hola())
        .send()
        .await
        .unwrap();

    assert_eq!(refused.status(), 401);
    assert_eq!(refused.headers()["x-should-retry"], "false");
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
    // long ago. Why is the gateway's to know: the phone hears that it was
    // not taken, and nothing of what went wrong.
    let token = Signer::impostor().token("maria");
    let who = json!({ "provider": "google", "token": token });
    assert_eq!(
        post_json(&format!("{gateway}/session"), &who).await,
        (
            refused,
            gateway_refusal("that sign-in was not taken", "sign_in_not_taken")
        )
    );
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

/// A gateway whose coding model is `provider`, where Maria signed in and
/// bought a plan that gives `credits`: the gateway, its RevenueCat, and
/// her session.
async fn with_a_plan(provider: &Provider, credits: i64) -> (String, Ledger, String) {
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(credits));
    let gateway = gateway(provider, &ledger).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;
    (gateway, ledger, maria)
}

#[tokio::test]
async fn a_call_may_write_only_as_much_as_the_credits_left_pay_for() {
    // Each answer costs 30 credits; a token written costs a tenth of one.
    let answer = || said(json!([]), 1000, 100);
    let provider = Provider::answering(vec![answer(), answer()]);
    let (gateway, ledger, maria) = with_a_plan(&provider, 160).await;

    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(100));
    // What it reads is less than a credit.
    assert_eq!(max_tokens(&provider), [1_584, 1_284]);

    // A hundred credits left pay for fewer tokens than a call is worth.
    assert_eq!(
        call(&gateway, Some(&maria)).await,
        (
            StatusCode::PAYMENT_REQUIRED,
            gateway_refusal(
                "the plan's credits left are too few for a call",
                "too_few_credits"
            )
        )
    );
    assert_eq!(provider.calls().len(), 2);
}

/// A call that may search the web and read pages.
fn on_the_web() -> Value {
    json!({
        "messages": [{ "role": "user", "content": "Hola" }],
        "tools": [
            { "type": "web_search_20250305", "name": "web_search" },
            { "type": "web_fetch_20250910", "name": "web_fetch" },
        ],
    })
}

#[tokio::test]
async fn each_search_on_the_web_is_paid_on_top_of_the_tokens() {
    // 1000 tokens read and 100 written cost 30 credits; two searches, a
    // cent each, 200 more.
    let (status, mut answer) = said(json!([]), 1000, 100);
    answer["usage"]["server_tool_use"] =
        json!({ "web_search_requests": 2, "web_fetch_requests": 1 });
    let provider = Provider::answering(vec![(status, answer)]);
    let (gateway, ledger, maria) = with_a_plan(&provider, 2_000).await;

    let (status, _) = coding_call(&gateway, Some(&maria), &on_the_web()).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(1_770));
}

#[tokio::test]
async fn a_call_on_the_web_is_let_in_only_if_the_credits_pay_for_its_searches_and_pages() {
    // At most 3 searches, 300 credits, and 54,000 tokens of results and
    // pages read, 1,350: more than these credits, with 1,000 tokens to
    // write on top.
    let provider = Provider::answering(vec![said(json!([]), 1000, 100)]);
    let (gateway, ledger, maria) = with_a_plan(&provider, 1_500).await;

    let (status, refusal) = coding_call(&gateway, Some(&maria), &on_the_web()).await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED);
    assert_eq!(
        serde_json::from_str::<Value>(&refusal).unwrap(),
        gateway_refusal(
            "the plan's credits left are too few for a call",
            "too_few_credits"
        )
    );
    assert!(provider.calls().is_empty());

    // Without the web, the same credits pay for a call.
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(1_470));
}

#[tokio::test]
async fn credits_end_with_a_call_that_read_more_than_they_pay_for() {
    // What a call reads is only guessed before: this one read 100,000
    // tokens, for 2,000 credits.
    let provider = Provider::answering(vec![said(json!([]), 100_000, 100)]);
    let (gateway, ledger, maria) = with_a_plan(&provider, 1_000).await;

    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(0));

    assert_eq!(
        call(&gateway, Some(&maria)).await,
        (
            StatusCode::PAYMENT_REQUIRED,
            gateway_refusal(
                "no plan pays for this, or its credits are used up",
                "unpaid"
            )
        )
    );
}

#[tokio::test]
async fn an_answer_that_does_not_say_what_it_used_costs_the_most_it_could() {
    let no_usage = (
        StatusCode::OK,
        json!({ "role": "assistant", "content": [], "stop_reason": "end_turn" }),
    );
    let provider = Provider::answering(vec![no_usage]);
    let (gateway, ledger, maria) = with_a_plan(&provider, 10_000).await;

    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);

    assert_eq!(max_tokens(&provider), [32_000]);
    assert_eq!(
        ledger.credits(&ledger.customer()),
        Some(10_000 - A_WHOLE_CALL)
    );
}

#[tokio::test]
async fn calls_side_by_side_are_let_in_while_the_credits_cover_them_all() {
    let answer = || said(json!([]), 1000, 100);
    let provider = Provider::answering(vec![answer(), answer()]).slowly(Duration::from_millis(300));
    let (gateway, ledger, maria) = with_a_plan(&provider, 2 * A_WHOLE_CALL).await;

    let (one, other) = tokio::join!(call(&gateway, Some(&maria)), call(&gateway, Some(&maria)));

    assert_eq!((one.0, other.0), (StatusCode::OK, StatusCode::OK));
    assert_eq!(max_tokens(&provider), [32_000, 32_000]);
    assert_eq!(
        ledger.credits(&ledger.customer()),
        Some(2 * A_WHOLE_CALL - 60)
    );
}

#[tokio::test]
async fn what_a_call_under_way_reserved_is_not_lent_to_another() {
    let answer = || said(json!([]), 1000, 100);
    let provider =
        Provider::answering(vec![answer(), answer(), answer()]).slowly(Duration::from_millis(300));
    // What is left after one whole call pays for 7,974 tokens of another,
    // on top of what it reads.
    let (gateway, ledger, maria) = with_a_plan(&provider, A_WHOLE_CALL + 799).await;

    let (one, other) = tokio::join!(call(&gateway, Some(&maria)), call(&gateway, Some(&maria)));

    assert_eq!((one.0, other.0), (StatusCode::OK, StatusCode::OK));
    let mut let_write = max_tokens(&provider);
    let_write.sort();
    assert_eq!(let_write, [7_974, 32_000]);
    // Once both ended, what they reserved is free again.
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(max_tokens(&provider)[2], 32_000);
    assert_eq!(
        ledger.credits(&ledger.customer()),
        Some(A_WHOLE_CALL + 799 - 90)
    );

    // Too little left past one whole call, and the other is refused.
    let provider = Provider::answering(vec![answer()]).slowly(Duration::from_millis(300));
    let (gateway, _, maria) = with_a_plan(&provider, A_WHOLE_CALL + 50).await;
    let (one, other) = tokio::join!(call(&gateway, Some(&maria)), call(&gateway, Some(&maria)));
    let mut went = [one.0, other.0];
    went.sort();
    assert_eq!(went, [StatusCode::OK, StatusCode::PAYMENT_REQUIRED]);
}

#[tokio::test]
async fn a_call_that_failed_or_that_the_phone_left_frees_what_it_reserved() {
    let refusal = (
        StatusCode::INTERNAL_SERVER_ERROR,
        json!({ "type": "error", "error": { "message": "no" } }),
    );
    let answer = || said(json!([]), 1000, 100);
    let provider = Provider::answering(vec![refusal, answer(), answer(), answer()])
        .slowly(Duration::from_millis(300));
    let (gateway, ledger, maria) = with_a_plan(&provider, A_WHOLE_CALL).await;

    // The provider bills for no call it refuses.
    let went = call(&gateway, Some(&maria)).await.0;
    assert_eq!(went, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(ledger.credits(&ledger.customer()), Some(A_WHOLE_CALL));

    // A phone that goes away before the model answers hangs up on it:
    // nothing came back, and nothing is charged.
    let left = reqwest::Client::new()
        .post(format!("{gateway}/v1/messages"))
        .bearer_auth(&maria)
        .timeout(Duration::from_millis(50))
        .json(&hola())
        .send()
        .await;
    assert!(left.is_err());
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(ledger.credits(&ledger.customer()), Some(A_WHOLE_CALL));

    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    let let_write = max_tokens(&provider);
    assert_eq!(let_write[0], 32_000);
    assert!(let_write[1..].iter().all(|tokens| *tokens > 31_000));
}

#[tokio::test]
async fn a_phone_that_stops_an_answer_hangs_up_on_the_model_and_pays_for_what_was_written() {
    // Read 1,000 tokens, and would write a thousand times ten.
    let words =
        vec![json!({ "type": "text", "text": "forty bytes of text, more or less, ok. " }); 1000];
    let provider = Provider::answering(vec![said(json!(words), 1000, 10_000)])
        .writing_every(Duration::from_millis(20));
    let (gateway, ledger, maria) = with_a_plan(&provider, 10_000).await;

    let mut answer = reqwest::Client::new()
        .post(format!("{gateway}/v1/messages?beta=true"))
        .bearer_auth(&maria)
        .json(&hola())
        .send()
        .await
        .unwrap()
        .bytes_stream();
    for _ in 0..30 {
        answer.next().await.unwrap().unwrap();
    }
    drop(answer);
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert!(provider.was_hung_up_on());
    // 20 credits for what it read, and a tenth of one for each token of
    // the ten or so blocks of about ten tokens that came back: far from
    // the 3,201 a whole call may cost, or the 1,020 of the whole answer.
    let charged = 10_000 - ledger.credits(&ledger.customer()).unwrap();
    assert!((21..=40).contains(&charged), "charged {charged}");
}

#[tokio::test]
async fn a_charge_revenuecat_does_not_take_is_owed_until_it_does() {
    let answer = || said(json!([]), 1000, 100);
    let provider = Provider::answering(vec![answer(), answer()]);
    let (gateway, ledger, maria) = with_a_plan(&provider, 1_000).await;

    // It is tried a few times, and the call is answered all the same.
    ledger.take_nothing();
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.takings_asked.load(Ordering::SeqCst), 3);
    assert_eq!(ledger.credits(&ledger.customer()), Some(1_000));

    // RevenueCat still says what is left, but the next call waits for what
    // is owed.
    assert_eq!(
        call(&gateway, Some(&maria)).await,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            gateway_refusal("an earlier call is not paid for yet", "earlier_call_unpaid")
        )
    );
    assert_eq!(provider.calls().len(), 1);

    ledger.take_again();
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), Some(940));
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
async fn whoever_is_signed_in_can_ask_what_their_plan_has_left_and_when_it_renews() {
    let provider = Provider::answering(vec![said(json!([]), 1000, 100)]);
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(500));
    let gateway = gateway(&provider, &ledger).await;
    let credits = format!("{gateway}/credits");

    assert_eq!(get_as(&credits, None).await.0, StatusCode::UNAUTHORIZED);
    let maria = sign_in(&gateway, &google, "maria").await;
    assert_eq!(
        get_as(&credits, Some(&maria)).await,
        (StatusCode::OK, json!({ "left": 0, "renews": null }))
    );

    buy(&gateway, &maria, "token-1").await;
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(
        get_as(&credits, Some(&maria)).await,
        (StatusCode::OK, json!({ "left": 470, "renews": RENEWS_AT }))
    );

    // A gateway that charges nobody has nothing to say.
    let free = serve(router(free_coding_config(&Provider::default()).await)).await;
    let asked = get_as(&format!("{free}/credits"), None).await;
    assert_eq!(asked.0, StatusCode::NOT_FOUND);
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

    // The call under way when it goes down is answered, and is owed: what
    // it cost is only known once it is made.
    ledger.go_down();
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(ledger.credits(&ledger.customer()), left);

    // From then on nothing reaches the model.
    assert_eq!(
        call(&gateway, Some(&maria)).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(provider.calls().len(), 2);

    // Back up, it takes what is owed, then what the next call costs.
    ledger.come_back_up();
    assert_eq!(call(&gateway, Some(&maria)).await.0, StatusCode::OK);
    assert_eq!(provider.calls().len(), 3);
    assert_eq!(
        ledger.credits(&ledger.customer()),
        left.map(|left| left - 60)
    );
}
