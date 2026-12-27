import {
  BasicConstraintsExtension,
  Extension,
  X509Certificate,
  X509CertificateGenerator,
} from "npm:@peculiar/x509@1.14.2";
import {
  exportJWK,
  exportPKCS8,
  generateKeyPair,
  SignJWT,
} from "npm:jose@6.1.3";
import { agentGateway } from "../../supabase/functions/agent-gateway/gateway.ts";
import type { Settings } from "../../supabase/functions/agent-gateway/settings.ts";

export const WEEK_MS = 7 * 24 * 60 * 60 * 1000;
export const fromNow = (ms: number) => new Date(Date.now() + ms);

function serve(answer: (request: Request) => Response | Promise<Response>) {
  const server = Deno.serve(
    { port: 0, hostname: "127.0.0.1", onListen() {} },
    answer,
  );
  return { server, url: `http://127.0.0.1:${server.addr.port}` };
}

const rsa = await generateKeyPair("RS256", { extractable: true });
const ec = await generateKeyPair("ES256", { extractable: true });

const signInKeysServer = serve(async () =>
  Response.json({
    keys: [{ ...await exportJWK(rsa.publicKey), kid: "one", alg: "RS256" }],
  })
);

export function identityToken(
  person: string,
  { audience = "the-app", issuer = "https://accounts.google.com" } = {},
  key = rsa.privateKey,
) {
  return new SignJWT({})
    .setProtectedHeader({ alg: "RS256", kid: "one" })
    .setSubject(person)
    .setAudience(audience)
    .setIssuer(issuer)
    .setExpirationTime("1 hour")
    .sign(key);
}

export const googlePlay = {
  purchases: new Map<string, object>(),
  acknowledged: [] as string[],
  asked: 0,
  isDown: false,
};

const google = serve((request) => {
  const { pathname } = new URL(request.url);
  if (pathname === "/token") {
    return Response.json({ access_token: "play", expires_in: 3600 });
  }
  if (request.headers.get("authorization") !== "Bearer play") {
    return new Response("no", { status: 401 });
  }
  const acknowledging = pathname.match(/tokens\/(.+):acknowledge$/);
  if (acknowledging) {
    googlePlay.acknowledged.push(acknowledging[1]);
    return new Response();
  }
  googlePlay.asked++;
  if (googlePlay.isDown) return new Response("down", { status: 503 });
  const purchase = googlePlay.purchases.get(pathname.split("/").at(-1)!);
  return purchase
    ? Response.json(purchase)
    : new Response("gone", { status: 410 });
});

export const googlePlayPurchase = ({
  state = "ACTIVE",
  started = fromNow(-1000),
  expires = fromNow(4 * WEEK_MS),
  product = "plan_monthly",
  renews = true,
  onTrial = false,
  isTest = false,
  isAcknowledged = true,
  replaces = undefined as string | undefined,
} = {}) => ({
  subscriptionState: `SUBSCRIPTION_STATE_${state}`,
  startTime: started.toISOString(),
  linkedPurchaseToken: replaces,
  acknowledgementState: `ACKNOWLEDGEMENT_STATE_${
    isAcknowledged ? "ACKNOWLEDGED" : "PENDING"
  }`,
  ...(isTest && { testPurchase: {} }),
  lineItems: [{
    productId: product,
    expiryTime: expires.toISOString(),
    autoRenewingPlan: { autoRenewEnabled: renews },
    offerPhase: onTrial ? { freeTrial: {} } : { basePrice: {} },
  }],
});

const P256 = { name: "ECDSA", namedCurve: "P-256", hash: "SHA-256" };

async function certificateChain({ isMarked }: { isMarked: boolean }) {
  const newKeys = () =>
    crypto.subtle.generateKey(P256, true, ["sign", "verify"]);
  const [rootKeys, intermediateKeys, signingKeys] = await Promise.all([
    newKeys(),
    newKeys(),
    newKeys(),
  ]);
  const validity = {
    notBefore: fromNow(-1000 * 3600),
    notAfter: fromNow(WEEK_MS),
  };
  const mark = (id: string) =>
    isMarked ? [new Extension(id, false, new Uint8Array([5, 0]))] : [];
  const root = await X509CertificateGenerator.createSelfSigned({
    name: "CN=Root",
    keys: rootKeys,
    signingAlgorithm: P256,
    ...validity,
    extensions: [new BasicConstraintsExtension(true)],
  });
  const intermediate = await X509CertificateGenerator.create({
    subject: "CN=Intermediate",
    issuer: root.subject,
    publicKey: intermediateKeys.publicKey,
    signingKey: rootKeys.privateKey,
    signingAlgorithm: P256,
    ...validity,
    extensions: [
      new BasicConstraintsExtension(true),
      ...mark("1.2.840.113635.100.6.2.1"),
    ],
  });
  const signing = await X509CertificateGenerator.create({
    subject: "CN=Signing",
    issuer: intermediate.subject,
    publicKey: signingKeys.publicKey,
    signingKey: intermediateKeys.privateKey,
    signingAlgorithm: P256,
    ...validity,
    extensions: mark("1.2.840.113635.100.6.11.1"),
  });
  const inBase64 = (one: X509Certificate) => one.toString("base64");
  return {
    root,
    key: signingKeys.privateKey,
    x5c: [signing, intermediate, root].map(inBase64),
  };
}

export type Chain = Awaited<ReturnType<typeof certificateChain>>;
export const appleChain = await certificateChain({ isMarked: true });
export const strangersChain = await certificateChain({ isMarked: true });

export const signedByApple = (
  payload: object,
  { key, x5c }: Chain = appleChain,
) =>
  new SignJWT({ signedDate: Date.now(), ...payload })
    .setProtectedHeader({ alg: "ES256", x5c })
    .sign(key);

export const appStoreTransaction = (id: string, {
  started = fromNow(-1000),
  expires = fromNow(4 * WEEK_MS),
  environment = "Production",
  ...others
}: Record<string, unknown> & {
  started?: Date;
  expires?: Date;
  environment?: string;
} = {}) => ({
  originalTransactionId: id,
  originalPurchaseDate: +started,
  expiresDate: +expires,
  bundleId: "the-app",
  productId: "plan_monthly",
  environment,
  ...others,
});

export const appStore = {
  errorCode: undefined as number | undefined,
  statuses: new Map<
    string,
    { status: number; transaction: object; renewal: object }
  >(),
};

const appStoreServer = (environment: string) =>
  serve(async (request) => {
    const id = new URL(request.url).pathname.split("/").at(-1)!;
    const held = appStore.statuses.get(`${environment} ${id}`);
    if (!held || appStore.errorCode) {
      const errorCode = appStore.errorCode ?? 4040010;
      return Response.json({ errorCode }, { status: 404 });
    }
    return Response.json({
      data: [{
        lastTransactions: [{
          originalTransactionId: id,
          status: held.status,
          signedTransactionInfo: await signedByApple(held.transaction),
          signedRenewalInfo: await signedByApple(held.renewal),
        }],
      }],
    });
  });
const production = appStoreServer("Production");
const sandbox = appStoreServer("Sandbox");

const serverSentEvent = (type: string, data: object) =>
  `event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`;

/** What Claude streams, in the order it streams it. */
export function claudeEvents(
  {
    usage = {},
    words = ["Fet."],
    writes,
    stopReason = "end_turn",
    outputTokens = 100,
  }: {
    usage?: object;
    words?: string[];
    /** The pieces of a file it writes, in place of its words. */
    writes?: string[];
    stopReason?: string;
    outputTokens?: number;
  } = {},
): string[] {
  return [
    serverSentEvent("message_start", {
      message: { usage: { input_tokens: 1000, output_tokens: 1, ...usage } },
    }),
    serverSentEvent("content_block_start", {
      index: 0,
      content_block: { type: "text", text: "" },
    }),
    ...(writes ?? words).map((piece) =>
      serverSentEvent("content_block_delta", {
        index: 0,
        delta: writes
          ? { type: "input_json_delta", partial_json: piece }
          : { type: "text_delta", text: piece },
      })
    ),
    serverSentEvent("content_block_stop", { index: 0 }),
    serverSentEvent("message_delta", {
      delta: { stop_reason: stopReason },
      usage: { output_tokens: outputTokens, ...usage },
    }),
    serverSentEvent("message_stop", {}),
  ];
}

type Answer = {
  events?: string[];
  /** Never ends once its events are sent. */
  stalls?: boolean;
  refuses?: number;
  after?: Promise<void>;
};

export const claude = {
  answers: [] as Answer[],
  // deno-lint-ignore no-explicit-any
  calls: [] as { body: any; headers: Headers }[],
  hungUpOn: 0,
};

const anthropic = serve(async (request) => {
  claude.calls.push({ body: await request.json(), headers: request.headers });
  const answer = claude.answers.shift() ?? {};
  await answer.after;
  if (answer.refuses) {
    return Response.json({ error: { message: "no" } }, {
      status: answer.refuses,
    });
  }
  const utf8 = new TextEncoder();
  return new Response(
    new ReadableStream({
      start(phone) {
        for (const event of answer.events ?? claudeEvents()) {
          phone.enqueue(utf8.encode(event));
        }
        if (!answer.stalls) phone.close();
      },
      cancel() {
        claude.hungUpOn++;
      },
    }),
    { headers: { "content-type": "text/event-stream" } },
  );
});

export const elevenLabs = {
  talks: new Map<string, object>(),
  latest: "",
  urlsSigned: 0,
  isDown: false,
};

const voice = serve((request) => {
  const { pathname } = new URL(request.url);
  if (elevenLabs.isDown) return new Response("down", { status: 500 });
  if (pathname.endsWith("/get-signed-url")) {
    elevenLabs.urlsSigned++;
    elevenLabs.latest = crypto.randomUUID();
    const signed_url = `wss://labs/talk?conversation_id=${elevenLabs.latest}`;
    return Response.json({ signed_url });
  }
  const talk = elevenLabs.talks.get(pathname.split("/").at(-1)!);
  return talk ? Response.json(talk) : new Response("no", { status: 404 });
});

export const settings: Settings = {
  sessionSecret: "the-secret-of-these-tests",
  signInProviders: [
    {
      name: "google",
      issuers: ["https://accounts.google.com"],
      appIds: ["the-app"],
      keysUrl: signInKeysServer.url,
    },
    {
      name: "apple",
      issuers: ["https://appleid.apple.com"],
      appIds: ["the-app"],
      keysUrl: signInKeysServer.url,
    },
  ],
  weeklyCredits: 1000,
  trialWeeklyCredits: 200,
  isFree: false,
  acceptsTestPurchases: false,
  googlePlay: {
    package: "the.app",
    serviceAccount: {
      client_email: "gateway@google",
      private_key: await exportPKCS8(rsa.privateKey),
    },
    tokenUrl: `${google.url}/token`,
    apiUrl: google.url,
  },
  appStore: {
    bundleId: "the-app",
    issuerId: "issuer",
    keyId: "key",
    privateKey: await exportPKCS8(ec.privateKey),
    apiUrl: production.url,
    sandboxApiUrl: sandbox.url,
    rootCertificate: appleChain.root.toString("pem"),
  },
  anthropic: { apiUrl: anthropic.url, apiKey: "claude-key" },
  elevenLabs: { apiUrl: voice.url, apiKey: "labs-key", agentId: "the-agent" },
};

export function resetSimulatedServices() {
  claude.answers = [];
  claude.calls = [];
  claude.hungUpOn = 0;
  googlePlay.acknowledged = [];
  googlePlay.asked = 0;
  googlePlay.isDown = false;
  appStore.errorCode = undefined;
  elevenLabs.isDown = false;
  elevenLabs.urlsSigned = 0;
}

/** Someone new each time, so tests share a database without meeting. */
export class Person {
  session = "";
  readonly name: string = crypto.randomUUID();
  private readonly gateway: (request: Request) => Promise<Response>;

  constructor(changed: Partial<Settings> = {}) {
    this.gateway = agentGateway({ ...settings, ...changed });
  }

  static async signedIn(changed: Partial<Settings> = {}) {
    const person = new Person(changed);
    await person.signIn();
    return person;
  }

  static async withPlan(
    bought: Parameters<typeof googlePlayPurchase>[0] = {},
    changed: Partial<Settings> = {},
  ) {
    const person = await Person.signedIn(changed);
    const answer = await person.buyAtGooglePlay(bought);
    if (answer.status !== 204) throw new Error(await answer.text());
    return person;
  }

  request(method: string, path: string, body?: object, signal?: AbortSignal) {
    return this.gateway(
      new Request(`http://gateway/agent-gateway${path}`, {
        method,
        headers: this.session
          ? { authorization: `Bearer ${this.session}` }
          : {},
        body: body && JSON.stringify(body),
        signal,
      }),
    );
  }

  async signIn() {
    const token = await identityToken(this.name);
    const answer = await this.request("POST", "/session", {
      provider: "google",
      token,
    });
    ({ session: this.session } = await answer.json());
  }

  get account(): string {
    return JSON.parse(atob(this.session.split(".")[1])).sub;
  }

  readonly playToken: string = crypto.randomUUID();

  buyAtGooglePlay(bought: Parameters<typeof googlePlayPurchase>[0] = {}) {
    googlePlay.purchases.set(this.playToken, googlePlayPurchase(bought));
    return this.submitPurchase("android", this.playToken);
  }

  submitPurchase(platform: string, token: string) {
    const product = "plan_monthly";
    return this.request("POST", "/purchases", { platform, token, product });
  }

  ask(call: object = {}, signal?: AbortSignal) {
    const messages = [{ role: "user", content: "Hola" }];
    return this.request("POST", "/v1/messages?beta=true", {
      messages,
      max_tokens: 1000,
      ...call,
    }, signal);
  }

  async credits(): Promise<{ left: number; renews: number | null }> {
    return await (await this.request("GET", "/credits")).json();
  }

  async creditsLeft(): Promise<number> {
    return (await this.credits()).left;
  }
}

export async function refusalOf(asking: Promise<Response>) {
  const answer = await asking;
  return [answer.status, (await answer.json()).kind];
}

async function editOrDeleteRows(
  table: string,
  account: string,
  changed?: object,
) {
  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  const answer = await fetch(
    `${Deno.env.get("SUPABASE_URL")}/rest/v1/${table}?account=eq.${account}`,
    {
      method: changed ? "PATCH" : "DELETE",
      headers: {
        apikey: key,
        authorization: `Bearer ${key}`,
        "content-type": "application/json",
      },
      body: changed && JSON.stringify(changed),
    },
  );
  if (!answer.ok) throw new Error(await answer.text());
}

export const editSavedPurchases = (of: Person, changed: object) =>
  editOrDeleteRows("plan_purchases", of.account, changed);
export const editSavedCharges = (of: Person, changed: object) =>
  editOrDeleteRows("model_charges", of.account, changed);

export async function deleteSavedDataOf(person: { account: string }) {
  await editOrDeleteRows("plan_purchases", person.account);
  await editOrDeleteRows("model_charges", person.account);
}
