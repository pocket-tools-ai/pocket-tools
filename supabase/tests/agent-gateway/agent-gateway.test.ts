import { assert, assertEquals, assertThrows } from "jsr:@std/assert@1";
import { settingsFromEnvironment } from "../../functions/agent-gateway/settings.ts";
import {
  appStore,
  appStoreTransaction,
  claude,
  claudeEvents,
  deleteSavedDataOf,
  editSavedCharges,
  editSavedPurchases,
  elevenLabs,
  fromNow,
  googlePlay,
  googlePlayPurchase,
  identityToken,
  Person,
  refusalOf,
  resetSimulatedServices,
  settings,
  signedByApple,
  strangersChain,
  WEEK_MS,
} from "./simulated.ts";

function test(name: string, run: () => Promise<void>) {
  Deno.test({
    name,
    // The simulated services and jose's keys outlive each test.
    sanitizeOps: false,
    sanitizeResources: false,
    async fn() {
      resetSimulatedServices();
      await run();
    },
  });
}

const pause = (ms = 300) =>
  new Promise<undefined>((resolve) => setTimeout(() => resolve(undefined), ms));

test("a free gateway serves whoever calls, up to one amount a week for all", async () => {
  const everybody = { account: "everybody" };
  await deleteSavedDataOf(everybody);
  const free = { isFree: true, sessionSecret: "", weeklyCredits: 1_000_000 };
  const answer = await new Person(free).ask();
  assertEquals(answer.status, 200);
  await answer.text();
  // More than one person can have at once.
  for (let begun = 0; begun < 7; begun++) {
    const talk = await new Person(free).request("POST", "/voice/talk", {});
    assertEquals(talk.status, 200);
    await talk.body?.cancel();
  }
  assertEquals(await refusalOf(new Person(free).buyAtGooglePlay()), [
    404,
    "charges_nobody",
  ]);
  const spent = { ...free, weeklyCredits: 1 };
  assertEquals(await refusalOf(new Person(spent).ask()), [402, "unpaid"]);
  assertEquals(await refusalOf(new Person().ask()), [401, "signed_out"]);
  // `just dev` counts what it spends in the same account.
  await deleteSavedDataOf(everybody);
});

test("signing in takes a token Google or Apple signed for this app", async () => {
  const person = new Person();
  const signIn = (provider: string, token: string) =>
    person.request("POST", "/session", { provider, token });

  const apple = { issuer: "https://appleid.apple.com" };
  const taken = await signIn("apple", await identityToken("maria", apple));
  assertEquals(taken.status, 200);
  await taken.body?.cancel();
  const refused = [401, "sign_in_not_taken"];
  const another = { audience: "another-app" };
  assertEquals(
    await refusalOf(signIn("google", await identityToken("maria", another))),
    refused,
  );
  assertEquals(
    await refusalOf(signIn("google", await identityToken("maria", apple))),
    refused,
  );
  assertEquals(await refusalOf(signIn("google", "not a token")), refused);
  assertEquals(
    await refusalOf(signIn("facebook", await identityToken("maria"))),
    refused,
  );
});

test("published keys that can't be reached are not the person's fault", async () => {
  const [google] = settings.signInProviders;
  const keysUrl = "http://127.0.0.1:1";
  const person = new Person({ signInProviders: [{ ...google, keysUrl }] });
  const token = await identityToken("maria");
  assertEquals(
    await refusalOf(
      person.request("POST", "/session", { provider: "google", token }),
    ),
    [502, "signers_unreachable"],
  );
});

test("a call nobody pays for never reaches the model", async () => {
  const stranger = new Person();
  assertEquals(await refusalOf(stranger.ask()), [401, "signed_out"]);
  stranger.session = (await Person.signedIn({ sessionSecret: "another" }))
    .session;
  assertEquals(await refusalOf(stranger.ask()), [401, "signed_out"]);
  const unpaid = await Person.signedIn();
  assertEquals(await refusalOf(unpaid.ask()), [402, "unpaid"]);
  assertEquals(await unpaid.credits(), { left: 0, renews: null });
  assertEquals(claude.calls.length, 0);
});

test("a call is made with the gateway's key, model and limits, and comes back as it was written", async () => {
  const person = await Person.withPlan({}, { weeklyCredits: 100_000 });
  const answer = await person.ask({
    model: "claude-opus-5-6",
    max_tokens: 64_000,
    system: "You change a tool.",
    metadata: { user_id: "maria" },
    tools: [
      { name: "read_file", input_schema: { type: "object" } },
      { type: "web_search_20260318", name: "web_search", max_uses: 99 },
    ],
  });
  assertEquals(await answer.text(), claudeEvents().join(""));
  const [{ body, headers }] = claude.calls;
  assertEquals(headers.get("x-api-key"), "claude-key");
  assertEquals(body.model, "claude-sonnet-5-6");
  assertEquals(body.max_tokens, 32_000);
  assertEquals(body.system, "You change a tool.");
  assertEquals(body.metadata, undefined);
  assertEquals(body.tools[1], {
    type: "web_search_20250305",
    name: "web_search",
    max_uses: 3,
  });
});

test("the tools the provider runs and bills for are refused, but for the web's", async () => {
  const person = await Person.withPlan();
  const running = { type: "code_execution_20260521", name: "code_execution" };
  assertEquals(await refusalOf(person.ask({ tools: [running] })), [
    400,
    "tools_the_provider_runs",
  ]);
  assertEquals(claude.calls.length, 0);
});

test("each answer is taken from the week's credits, its searches on top", async () => {
  const person = await Person.withPlan();
  await (await person.ask()).text();
  assertEquals(await person.creditsLeft(), 970);

  const usage = {
    cache_read_input_tokens: 10_000,
    server_tool_use: { web_search_requests: 1 },
  };
  claude.answers = [{ events: claudeEvents({ usage }) }];
  await (await person.ask()).text();
  assertEquals(await person.creditsLeft(), 970 - 30 - 10 - 100);
});

test("a call may write only as much as the credits left pay for", async () => {
  const person = await Person.withPlan({}, { weeklyCredits: 500 });
  await (await person.ask({ max_tokens: 32_000 })).text();
  const [{ body }] = claude.calls;
  assert(body.max_tokens > 4_800 && body.max_tokens < 5_000);

  const poor = await Person.withPlan({}, { weeklyCredits: 50 });
  assertEquals(await refusalOf(poor.ask()), [402, "too_few_credits"]);
});

test("calls side by side are let in only while the credits cover them all", async () => {
  const person = await Person.withPlan({}, { weeklyCredits: 350 });
  let answer!: () => void;
  const after = new Promise<void>((resolve) => (answer = resolve));
  claude.answers = Array.from({ length: 6 }, () => ({ after }));
  const asking = Array.from({ length: 6 }, () => person.ask());
  const statuses = Promise.all(asking.map(async (asked) => {
    const answered = await asked;
    await answered.text();
    return answered.status;
  }));
  await pause();
  // What they hold back is not spent.
  assertEquals(await person.creditsLeft(), 350);
  answer();
  assertEquals((await statuses).sort(), [200, 200, 200, 402, 402, 402]);
  assertEquals(await person.creditsLeft(), 350 - 3 * 30);
});

test("a call the provider refuses costs nothing, and its refusal of the gateway is not the phone's", async () => {
  const person = await Person.withPlan();
  claude.answers = [{ refuses: 400 }, { refuses: 401 }];
  const refused = await person.ask();
  assertEquals(refused.status, 400);
  assertEquals(await refused.json(), { error: { message: "no" } });
  assertEquals(await refusalOf(person.ask()), [
    502,
    "coding_model_refuses_the_gateway",
  ]);
  assertEquals(await person.creditsLeft(), 1000);
});

test("a phone that stops an answer hangs up on the model and pays for what was written", async () => {
  const person = await Person.withPlan();
  const events = claudeEvents({ words: ["a".repeat(400)] }).slice(0, 3);
  claude.answers = [{ events, stalls: true }];
  const reader = (await person.ask()).body!.getReader();
  await reader.read();
  await pause();
  await reader.cancel();
  await pause();
  assertEquals(claude.hungUpOn, 1);
  // 20 credits read, and about 100 tokens written at a tenth each.
  const left = await person.creditsLeft();
  assert(left >= 968 && left <= 980, `${left} left`);
});

test("what was written before the model pauses does not wait for it to go on", async () => {
  const person = await Person.withPlan();
  claude.answers = [{ events: claudeEvents().slice(0, 3), stalls: true }];
  const reader = (await person.ask()).body!.getReader();
  const first = await Promise.race([reader.read(), pause(1_500)]);
  assert(first, "nothing came");
  assertEquals(
    new TextDecoder().decode(first.value),
    claudeEvents().slice(0, 3).join(""),
  );
  await reader.cancel();
});

test("a phone that stops before the model answers pays for what it had read", async () => {
  const person = await Person.withPlan({}, { weeklyCredits: 10_000 });
  claude.answers = [{ after: new Promise((later) => setTimeout(later, 500)) }];
  const stopping = new AbortController();
  const tools = [
    { type: "web_search_20250305", name: "web_search" },
    { type: "web_fetch_20250910", name: "web_fetch" },
  ];
  const asked = person.ask({ tools }, stopping.signal);
  await pause();
  stopping.abort();
  await (await asked).body?.cancel();
  const left = await person.creditsLeft();
  assert(left > 9_990 && left < 10_000, `${left} left`);
});

test("a model that can't be reached costs nothing", async () => {
  const closed = Deno.listen({ hostname: "127.0.0.1", port: 0 });
  const { port } = closed.addr;
  closed.close();
  const anthropic = {
    apiUrl: `http://127.0.0.1:${port}`,
    apiKey: "claude-key",
  };
  const person = await Person.withPlan({}, { anthropic });
  assertEquals(await refusalOf(person.ask()), [
    502,
    "coding_model_unreachable",
  ]);
  assertEquals(await person.creditsLeft(), 1000);
});

test("only text reaches the model, without the PDFs it fetched before", async () => {
  const person = await Person.withPlan();
  const askWith = (...content: object[]) =>
    person.ask({ messages: [{ role: "user", content }] });
  const url = "https://example.com/long.pdf";
  const document = { type: "document", source: { type: "url", url } };
  const page = (content: object) => ({
    type: "web_fetch_tool_result",
    tool_use_id: "one",
    content: { type: "web_fetch_result", url, content },
  });
  for (
    const block of [
      document,
      { type: "image", source: { type: "url", url } },
      { type: "document", source: { type: "file", file_id: "one" } },
      { type: "tool_result", tool_use_id: "one", content: [document] },
      page(document),
    ]
  ) assertEquals(await refusalOf(askWith(block)), [400, "only_text"]);
  assertEquals(claude.calls.length, 0);

  const read = { type: "text", media_type: "text/plain", data: "Hola" };
  const pdf = { type: "base64", media_type: "application/pdf", data: "JVBE" };
  const answer = await askWith(
    { type: "text", text: "Hola" },
    { type: "tool_result", tool_use_id: "two", content: "fet" },
    page({ type: "document", source: read }),
    page({ type: "document", source: pdf }),
  );
  assertEquals(answer.status, 200);
  await answer.text();
  const sent = claude.calls[0].body.messages[0].content;
  assertEquals(sent[2].content.content.source, read);
  assertEquals(sent[3].content.content.source.type, "text");
});

test("an answer cut off ends without its last event, and is charged for what came", async () => {
  const person = await Person.withPlan();
  const events = claudeEvents({ words: ["a".repeat(4000)] }).slice(0, 3);
  claude.answers = [{ events }];
  const text = await (await person.ask()).text();
  assert(!text.includes("message_stop"));
  const left = await person.creditsLeft();
  assert(left >= 879 && left <= 881, `${left} left`);
});

test("a file cut off while it is written is charged for what was written", async () => {
  const person = await Person.withPlan();
  const pieces = Array.from({ length: 1000 }, () => 'ab"\n');
  claude.answers = [{ events: claudeEvents({ writes: pieces }).slice(0, -3) }];
  await (await person.ask()).text();
  // 20 credits read, and 4000 characters written: 1000 tokens.
  const left = await person.creditsLeft();
  assert(left >= 879 && left <= 881, `${left} left`);
});

test("what is cached for an hour is charged what it costs", async () => {
  const person = await Person.withPlan();
  const usage = {
    input_tokens: 0,
    cache_creation_input_tokens: 10_000,
    cache_creation: { ephemeral_1h_input_tokens: 10_000 },
  };
  claude.answers = [{ events: claudeEvents({ usage, outputTokens: 0 }) }];
  await (await person.ask()).text();
  assertEquals(await person.creditsLeft(), 600);
});

test("an answer that never says what it used costs the most it could", async () => {
  const person = await Person.withPlan({ started: fromNow(-3_600_000) });
  claude.answers = [{ events: [] }];
  await (await person.ask()).text();
  await editSavedCharges(person, { made_at: fromNow(-500_000) });
  // 1,000 tokens at a tenth, and what little it read.
  const left = await person.creditsLeft();
  assert(left < 900 && left > 895, `${left} left`);
});

test("credits come back each week, and what was left does not pile up", async () => {
  const person = await Person.withPlan({ started: fromNow(-WEEK_MS + 60_000) });
  await (await person.ask()).text();
  const { left, renews } = await person.credits();
  assertEquals(left, 970);
  assert(Math.abs(renews! - +fromNow(60_000)) < 5_000);

  await editSavedPurchases(person, { started_at: fromNow(-WEEK_MS - 1) });
  await editSavedCharges(person, { made_at: fromNow(-10_000) });
  assertEquals(await person.creditsLeft(), 1000);
});

test("a trial gives its own amount, and a plan that stops this week says nothing follows", async () => {
  const trying = await Person.withPlan({ onTrial: true });
  assertEquals(await trying.creditsLeft(), 200);
  const leaving = await Person.withPlan({
    state: "CANCELED",
    renews: false,
    expires: fromNow(60_000),
  });
  assertEquals(await leaving.credits(), { left: 1000, renews: null });
});

test("a plan is its first account's, however often it is handed over", async () => {
  const maria = await Person.withPlan();
  assertEquals((await maria.buyAtGooglePlay()).status, 204);
  const thief = await Person.signedIn();
  assertEquals(
    await refusalOf(thief.submitPurchase("android", maria.playToken)),
    [
      409,
      "purchase_of_another_account",
    ],
  );
  assertEquals(await thief.creditsLeft(), 0);
  assertEquals(await maria.creditsLeft(), 1000);
});

test("a plan comes back from its store if the database is lost, with a full week", async () => {
  const person = await Person.withPlan();
  await (await person.ask()).text();
  await deleteSavedDataOf(person);
  assertEquals(await refusalOf(person.ask()), [402, "unpaid"]);
  assertEquals(
    (await person.submitPurchase("android", person.playToken)).status,
    204,
  );
  assertEquals(await person.creditsLeft(), 1000);
});

test("subscribing again before the end goes on with the same week, and the plan it replaces ends", async () => {
  const person = await Person.withPlan();
  await (await person.ask()).text();
  const again = crypto.randomUUID();
  googlePlay.purchases.set(
    again,
    googlePlayPurchase({
      replaces: person.playToken,
      expires: fromNow(5 * WEEK_MS),
    }),
  );
  assertEquals((await person.submitPurchase("android", again)).status, 204);
  assertEquals(await person.creditsLeft(), 970);
  googlePlay.purchases.delete(again);
  await editSavedPurchases(person, { checked_at: fromNow(-25 * 3600 * 1000) });
  assertEquals(await person.creditsLeft(), 0);
});

test("subscribing again under another sign-in moves the plan there, with what the week has spent", async () => {
  const before = await Person.withPlan();
  await (await before.ask()).text();
  const again = crypto.randomUUID();
  const purchase = googlePlayPurchase({ replaces: before.playToken });
  googlePlay.purchases.set(again, purchase);
  const after = await Person.signedIn();
  for (let handedOver = 0; handedOver < 2; handedOver++) {
    assertEquals((await after.submitPurchase("android", again)).status, 204);
    assertEquals(await after.creditsLeft(), 970);
  }
  assertEquals(await before.creditsLeft(), 0);
  assertEquals(await refusalOf(before.submitPurchase("android", again)), [
    409,
    "purchase_of_another_account",
  ]);
});

test("an account has the stores asked only so often", async () => {
  const person = await Person.signedIn();
  for (let handed = 0; handed < 60; handed++) {
    const answer = await person.submitPurchase("android", "made-up");
    assertEquals(answer.status, 400);
    await answer.body?.cancel();
  }
  assertEquals(await refusalOf(person.submitPurchase("android", "made-up")), [
    429,
    "too_many_purchases",
  ]);
  assertEquals(googlePlay.asked, 60);
});

test("a tester's plan stops paying once test purchases are not accepted", async () => {
  const tester = await Person.withPlan({ isTest: true }, {
    acceptsTestPurchases: true,
  });
  assertEquals(await tester.creditsLeft(), 1000);
  const later = new Person();
  later.session = tester.session;
  assertEquals(await later.creditsLeft(), 0);
  assertEquals(await refusalOf(later.ask()), [402, "unpaid"]);
});

test("a purchase nobody acknowledged is, or Google would give it back", async () => {
  const person = await Person.withPlan({ isAcknowledged: false });
  assertEquals(googlePlay.acknowledged, [person.playToken]);
});

test("Google Play purchases that are not a running plan give nothing", async () => {
  const person = await Person.signedIn();
  const nothing = [400, "purchase_not_taken"];
  assertEquals(
    await refusalOf(person.submitPurchase("android", "made-up")),
    nothing,
  );
  assertEquals(
    await refusalOf(person.buyAtGooglePlay({ product: "another" })),
    nothing,
  );
  assertEquals(
    await refusalOf(person.buyAtGooglePlay({ isTest: true })),
    nothing,
  );
  for (const state of ["ON_HOLD", "PAUSED", "EXPIRED"]) {
    await person.buyAtGooglePlay({ state });
    assertEquals(await refusalOf(person.ask()), [402, "unpaid"]);
  }
  const tester = await Person.withPlan({ isTest: true }, {
    acceptsTestPurchases: true,
  });
  assertEquals(await tester.creditsLeft(), 1000);
});

test("a plan that ran out is asked about again, and goes on once it renewed", async () => {
  const person = await Person.withPlan();
  const longAgo = { expires_at: fromNow(-1000), checked_at: fromNow(-70_000) };
  await editSavedPurchases(person, longAgo);
  assertEquals(await person.creditsLeft(), 1000);
  assertEquals(googlePlay.asked, 2);

  googlePlay.purchases.delete(person.playToken);
  await editSavedPurchases(person, longAgo);
  assertEquals(await refusalOf(person.ask()), [402, "unpaid"]);
  // Not again at once.
  assertEquals(await person.creditsLeft(), 0);
  assertEquals(googlePlay.asked, 3);
});

test("a refund shows within a day", async () => {
  const person = await Person.withPlan();
  googlePlay.purchases.set(
    person.playToken,
    googlePlayPurchase({ state: "EXPIRED" }),
  );
  assertEquals(await person.creditsLeft(), 1000);
  await editSavedPurchases(person, { checked_at: fromNow(-25 * 3600 * 1000) });
  assertEquals(await person.creditsLeft(), 0);
});

test("a store that is down stops only plans that ran out", async () => {
  const person = await Person.withPlan();
  googlePlay.isDown = true;
  const longAgo = fromNow(-25 * 3600 * 1000);
  await editSavedPurchases(person, { checked_at: longAgo });
  googlePlay.asked = 0;
  assertEquals(await person.creditsLeft(), 1000);
  assertEquals(await person.creditsLeft(), 1000);
  assertEquals(googlePlay.asked, 1);
  await editSavedPurchases(person, {
    checked_at: longAgo,
    expires_at: fromNow(-1),
  });
  assertEquals(await refusalOf(person.ask()), [503, "plan_not_looked_up"]);
  assertEquals(
    await refusalOf(person.submitPurchase("android", person.playToken)),
    [
      502,
      "store_unreachable",
    ],
  );
});

test("a plan bought at the App Store pays, in its grace period too", async () => {
  const person = await Person.signedIn();
  const id = crypto.randomUUID();
  const transaction = appStoreTransaction(id);
  const held = { status: 1, transaction, renewal: { autoRenewStatus: 1 } };
  appStore.statuses.set(`Production ${id}`, held);
  const submitPurchase = async () =>
    (await person.submitPurchase("ios", await signedByApple(transaction)))
      .status;
  assertEquals(await submitPurchase(), 204);
  assertEquals(await person.creditsLeft(), 1000);

  const lapsed = appStoreTransaction(id, { expires: fromNow(-1000) });
  const renewal = { autoRenewStatus: 1, gracePeriodExpiresDate: +fromNow(1e6) };
  appStore.statuses.set(`Production ${id}`, {
    status: 4,
    transaction: lapsed,
    renewal,
  });
  assertEquals(await submitPurchase(), 204);
  assertEquals(await person.creditsLeft(), 1000);

  appStore.statuses.set(`Production ${id}`, { ...held, status: 5 });
  assertEquals(await submitPurchase(), 204);
  assertEquals(await person.creditsLeft(), 0);
});

test("an App Store that says to ask again ends no plan", async () => {
  const person = await Person.signedIn();
  const id = crypto.randomUUID();
  const transaction = appStoreTransaction(id);
  const buy = async () =>
    person.submitPurchase("ios", await signedByApple(transaction));
  appStore.errorCode = 4040006;
  assertEquals(await refusalOf(buy()), [502, "store_unreachable"]);

  appStore.errorCode = undefined;
  const renewal = { autoRenewStatus: 1 };
  appStore.statuses.set(`Production ${id}`, {
    status: 1,
    transaction,
    renewal,
  });
  assertEquals((await buy()).status, 204);
  appStore.errorCode = 4040006;
  await editSavedPurchases(person, { checked_at: fromNow(-25 * 3600 * 1000) });
  assertEquals(await person.creditsLeft(), 1000);
});

test("a plan that renewed pays, though another of the account ended later", async () => {
  const person = await Person.withPlan();
  await editSavedPurchases(person, {
    expires_at: fromNow(-WEEK_MS),
    checked_at: fromNow(-WEEK_MS),
  });
  const cancelled = crypto.randomUUID();
  const ended = { state: "EXPIRED", expires: fromNow(-1000) };
  googlePlay.purchases.set(cancelled, googlePlayPurchase(ended));
  assertEquals((await person.submitPurchase("android", cancelled)).status, 204);
  assertEquals(await person.creditsLeft(), 1000);
});

test("an App Store trial gives the trial's amount", async () => {
  const person = await Person.signedIn();
  const id = crypto.randomUUID();
  const transaction = appStoreTransaction(id, {
    offerDiscountType: "FREE_TRIAL",
  });
  const renewal = { autoRenewStatus: 1 };
  appStore.statuses.set(`Production ${id}`, {
    status: 1,
    transaction,
    renewal,
  });
  await person.submitPurchase("ios", await signedByApple(transaction));
  assertEquals(await person.creditsLeft(), 200);
});

test("a transaction Apple did not sign for this app's plan gives nothing", async () => {
  const person = await Person.signedIn();
  const id = crypto.randomUUID();
  const transaction = appStoreTransaction(id);
  const renewal = { autoRenewStatus: 1 };
  appStore.statuses.set(`Production ${id}`, {
    status: 1,
    transaction,
    renewal,
  });
  const nothing = [400, "purchase_not_taken"];
  const submitPurchase = (token: string) =>
    refusalOf(person.submitPurchase("ios", token));

  assertEquals(
    await submitPurchase(await signedByApple(transaction, strangersChain)),
    nothing,
  );
  const [header, , signature] = (await signedByApple(transaction)).split(".");
  const changed = btoa(
    JSON.stringify({ ...transaction, signedDate: Date.now() }),
  )
    .replace(/=+$/, "");
  assertEquals(
    await submitPurchase(`${header}.${changed}.${signature}`),
    nothing,
  );
  const another = appStoreTransaction(id, { bundleId: "another-app" });
  assertEquals(await submitPurchase(await signedByApple(another)), nothing);
  const testers = appStoreTransaction(id, { environment: "Sandbox" });
  appStore.statuses.set(`Sandbox ${id}`, {
    status: 1,
    transaction: testers,
    renewal,
  });
  assertEquals(await submitPurchase(await signedByApple(testers)), nothing);
});

test("a talk is charged what ElevenLabs says it cost, once it is over", async () => {
  const person = await Person.withPlan();
  const talk = await (await person.request("POST", "/voice/talk", {})).json();
  assertEquals(talk.provider, "elevenlabs");
  assert(talk.token.includes(elevenLabs.latest));
  assertEquals(talk.config, { providerOptions: { agentId: "the-agent" } });

  const id = elevenLabs.latest;
  elevenLabs.talks.set(id, { status: "in-progress", metadata: {} });
  assertEquals(await person.creditsLeft(), 1000);
  elevenLabs.talks.set(id, { status: "done", metadata: { cost_fiat: 0.05 } });
  await editSavedCharges(person, { talk_asked_about_at: fromNow(-60_000) });
  assertEquals(await person.creditsLeft(), 500);
});

test("only so many talks go on at once, and one nobody joined costs nothing", async () => {
  const person = await Person.withPlan();
  const talk = () => person.request("POST", "/voice/talk", {});
  for (let begun = 0; begun < 5; begun++) {
    const answer = await talk();
    assertEquals(answer.status, 200);
    await answer.body?.cancel();
  }
  assertEquals(await refusalOf(talk()), [429, "talks_not_paid_yet"]);
  await editSavedCharges(person, { made_at: fromNow(-16 * 60 * 1000) });
  assertEquals((await talk()).status, 200);
});

test("talks that never say what they cost are given up on, and let others begin", async () => {
  const person = await Person.withPlan({ started: fromNow(-WEEK_MS / 2) });
  const talk = () => person.request("POST", "/voice/talk", {});
  for (let begun = 0; begun < 5; begun++) {
    await (await talk()).body?.cancel();
    const failed = { status: "failed", metadata: {} };
    elevenLabs.talks.set(elevenLabs.latest, failed);
  }
  assertEquals(await refusalOf(talk()), [429, "talks_not_paid_yet"]);
  await editSavedCharges(person, { made_at: fromNow(-61 * 60 * 1000) });
  const after = await talk();
  assertEquals(after.status, 200);
  await after.body?.cancel();

  await editSavedCharges(person, { settled: false });
  elevenLabs.isDown = true;
  await editSavedCharges(person, { made_at: fromNow(-61 * 60 * 1000) });
  assertEquals(await refusalOf(talk()), [429, "talks_not_paid_yet"]);
  await editSavedCharges(person, { made_at: fromNow(-WEEK_MS - 60_000) });
  assertEquals(await refusalOf(talk()), [502, "voice_model_unreachable"]);
  elevenLabs.isDown = false;
  assertEquals((await talk()).status, 200);
});

test("talks need a plan with credits, and ElevenLabs", async () => {
  const unpaid = await Person.signedIn();
  const talk = (person: Person) =>
    refusalOf(person.request("POST", "/voice/talk", {}));
  assertEquals(await talk(unpaid), [402, "unpaid"]);
  assertEquals(elevenLabs.urlsSigned, 0);
  const person = await Person.withPlan();
  elevenLabs.isDown = true;
  assertEquals(await talk(person), [502, "voice_model_unreachable"]);
});

test("the secret of sessions is too long to be found out", () => {
  Deno.env.set("PLAN_WEEKLY_CREDITS", "1");
  Deno.env.set("SESSION_SECRET", "x".repeat(31));
  assertThrows(settingsFromEnvironment, Error, "SESSION_SECRET");
  Deno.env.set("SESSION_SECRET", "x".repeat(32));
  assertEquals(settingsFromEnvironment().sessionSecret.length, 32);
  return Promise.resolve();
});

test("a gateway without the models' keys says what is not set up", async () => {
  const person = await Person.withPlan({}, {
    anthropic: undefined,
    elevenLabs: undefined,
  });
  assertEquals(await refusalOf(person.ask()), [503, "coding_model_not_set_up"]);
  assertEquals(await refusalOf(person.request("POST", "/voice/talk", {})), [
    503,
    "voice_not_set_up",
  ]);
});

test("nobody but the gateway reads or writes who paid and what they spent", async () => {
  const key = Deno.env.get("SUPABASE_ANON_KEY")!;
  const rest = `${Deno.env.get("SUPABASE_URL")}/rest/v1`;
  const headers = {
    apikey: key,
    "content-type": "application/json",
  };
  for (
    const table of ["plan_purchases", "model_charges", "store_lookups"]
  ) {
    const read = await fetch(`${rest}/${table}`, { headers });
    assertEquals(read.status, 401);
    await read.body?.cancel();
  }
  const settling = await fetch(`${rest}/rpc/set_final_cost`, {
    method: "POST",
    headers,
    body: JSON.stringify({ id: crypto.randomUUID(), credits: 0 }),
  });
  assertEquals(settling.status, 401);
  await settling.body?.cancel();
});
