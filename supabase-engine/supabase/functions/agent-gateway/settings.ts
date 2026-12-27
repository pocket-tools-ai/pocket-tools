import { APPLE_ROOT_CERTIFICATE } from "./apple-root-certificate.ts";

export type SignInProvider = {
  name: "google" | "apple";
  issuers: string[];
  /** The audiences its tokens may be for. */
  appIds: string[];
  keysUrl: string;
};

export type GooglePlaySettings = {
  package: string;
  serviceAccount: { client_email: string; private_key: string };
  tokenUrl: string;
  apiUrl: string;
};

export type AppStoreSettings = {
  bundleId: string;
  issuerId: string;
  keyId: string;
  privateKey: string;
  apiUrl: string;
  sandboxApiUrl: string;
  rootCertificate: string;
};

export type Settings = {
  /** Nobody signs in or pays: whoever calls shares one account's credits. */
  isFree: boolean;
  sessionSecret: string;
  signInProviders: SignInProvider[];
  weeklyCredits: number;
  trialWeeklyCredits: number;
  /** Testers' purchases cost them nothing. */
  acceptsTestPurchases: boolean;
  googlePlay?: GooglePlaySettings;
  appStore?: AppStoreSettings;
  anthropic?: { apiUrl: string; apiKey: string };
  elevenLabs?: { apiUrl: string; apiKey: string; agentId: string };
};

const optional = (name: string) => Deno.env.get(name) || undefined;

function required(name: string): string {
  const value = optional(name);
  if (!value) throw new Error(`${name} is not set`);
  return value;
}

function requiredCredits(name: string): number {
  const credits = Number(required(name));
  if (!Number.isSafeInteger(credits) || credits < 0) {
    throw new Error(`${name} is not a number of credits`);
  }
  return credits;
}

// Whoever signed in could find a shorter one out from their own session.
const MIN_SESSION_SECRET_LENGTH = 32;

function sessionSecret(): string {
  const secret = required("SESSION_SECRET");
  if (secret.length < MIN_SESSION_SECRET_LENGTH) {
    throw new Error(
      `SESSION_SECRET is shorter than ${MIN_SESSION_SECRET_LENGTH} characters`,
    );
  }
  return secret;
}

function signInProviders(): SignInProvider[] {
  const providers: SignInProvider[] = [];
  const googleIds = [
    optional("GOOGLE_CLIENT_ID"),
    optional("GOOGLE_DESKTOP_CLIENT_ID"),
  ].filter((id) => id !== undefined);
  if (googleIds.length) {
    providers.push({
      name: "google",
      issuers: ["accounts.google.com", "https://accounts.google.com"],
      appIds: googleIds,
      keysUrl: optional("GOOGLE_KEYS_URL") ??
        "https://www.googleapis.com/oauth2/v3/certs",
    });
  }
  const bundleId = optional("APPLE_BUNDLE_ID");
  if (bundleId) {
    providers.push({
      name: "apple",
      issuers: ["https://appleid.apple.com"],
      appIds: [bundleId],
      keysUrl: optional("APPLE_KEYS_URL") ??
        "https://appleid.apple.com/auth/keys",
    });
  }
  return providers;
}

function googlePlay(): GooglePlaySettings | undefined {
  const serviceAccount = optional("GOOGLE_PLAY_SERVICE_ACCOUNT");
  if (!serviceAccount) return undefined;
  return {
    package: required("GOOGLE_PLAY_PACKAGE"),
    serviceAccount: JSON.parse(serviceAccount),
    tokenUrl: optional("GOOGLE_TOKEN_URL") ??
      "https://oauth2.googleapis.com/token",
    apiUrl: optional("GOOGLE_PLAY_API_URL") ??
      "https://androidpublisher.googleapis.com",
  };
}

function appStore(): AppStoreSettings | undefined {
  const privateKey = optional("APP_STORE_PRIVATE_KEY");
  if (!privateKey) return undefined;
  return {
    bundleId: required("APPLE_BUNDLE_ID"),
    issuerId: required("APP_STORE_ISSUER_ID"),
    keyId: required("APP_STORE_KEY_ID"),
    // An .env file keeps a key on one line.
    privateKey: privateKey.replaceAll("\\n", "\n"),
    apiUrl: optional("APP_STORE_API_URL") ?? "https://api.storekit.apple.com",
    sandboxApiUrl: optional("APP_STORE_SANDBOX_API_URL") ??
      "https://api.storekit-sandbox.apple.com",
    rootCertificate: APPLE_ROOT_CERTIFICATE,
  };
}

function anthropic(): Settings["anthropic"] {
  const apiKey = optional("ANTHROPIC_API_KEY");
  if (!apiKey) return undefined;
  const apiUrl = optional("ANTHROPIC_API_URL") ?? "https://api.anthropic.com";
  return { apiUrl, apiKey };
}

function elevenLabs(): Settings["elevenLabs"] {
  const apiKey = optional("ELEVENLABS_API_KEY");
  const agentId = optional("ELEVENLABS_AGENT_ID");
  if (!apiKey || !agentId) return undefined;
  const apiUrl = optional("ELEVENLABS_API_URL") ?? "https://api.elevenlabs.io";
  return { apiUrl, apiKey, agentId };
}

/** The `*_URL` ones are only for tests. */
export function settingsFromEnvironment(): Settings {
  const isFree = optional("FREE_FOR_EVERYBODY") === "true";
  return {
    isFree,
    sessionSecret: isFree ? "" : sessionSecret(),
    signInProviders: signInProviders(),
    weeklyCredits: requiredCredits("PLAN_WEEKLY_CREDITS"),
    trialWeeklyCredits: requiredCredits(
      optional("TRIAL_WEEKLY_CREDITS")
        ? "TRIAL_WEEKLY_CREDITS"
        : "PLAN_WEEKLY_CREDITS",
    ),
    acceptsTestPurchases: optional("ACCEPT_TEST_PURCHASES") === "true",
    googlePlay: googlePlay(),
    appStore: appStore(),
    anthropic: anthropic(),
    elevenLabs: elevenLabs(),
  };
}
