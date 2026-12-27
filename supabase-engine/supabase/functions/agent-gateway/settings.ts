import { APPLE_ROOT_CERTIFICATE } from "./apple-root-certificate.ts";

export type SignInProvider = {
  name: "google" | "apple";
  issuers: string[];
  /** The audiences its tokens may be for. */
  appIds: string[];
  keysUrl: string;
};

export type GooglePlay = {
  package: string;
  serviceAccount: { client_email: string; private_key: string };
  tokenUrl: string;
  apiUrl: string;
};

export type AppStore = {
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
  googlePlay?: GooglePlay;
  appStore?: AppStore;
  anthropic?: { apiUrl: string; apiKey: string };
  elevenLabs?: { apiUrl: string; apiKey: string; agentId: string };
};

function needed(name: string): string {
  const value = Deno.env.get(name);
  if (!value) throw new Error(`${name} is not set`);
  return value;
}

function credits(name: string, value: string): number {
  const credits = Number(value);
  if (!Number.isSafeInteger(credits) || credits < 0) {
    throw new Error(`${name} is not a number of credits`);
  }
  return credits;
}

/** The `*_URL` ones are only for tests. */
export function settingsFromEnvironment(): Settings {
  const setting = (name: string) => Deno.env.get(name) || undefined;
  const googleIds = [
    setting("GOOGLE_CLIENT_ID"),
    setting("GOOGLE_DESKTOP_CLIENT_ID"),
  ].filter((id) => id !== undefined);
  const bundleId = setting("APPLE_BUNDLE_ID");
  const signInProviders: SignInProvider[] = [];
  if (googleIds.length) {
    signInProviders.push({
      name: "google",
      issuers: ["accounts.google.com", "https://accounts.google.com"],
      appIds: googleIds,
      keysUrl: setting("GOOGLE_KEYS_URL") ??
        "https://www.googleapis.com/oauth2/v3/certs",
    });
  }
  if (bundleId) {
    signInProviders.push({
      name: "apple",
      issuers: ["https://appleid.apple.com"],
      appIds: [bundleId],
      keysUrl: setting("APPLE_KEYS_URL") ??
        "https://appleid.apple.com/auth/keys",
    });
  }

  const isFree = setting("FREE_FOR_EVERYBODY") === "true";
  const weekly = needed("PLAN_WEEKLY_CREDITS");
  const serviceAccount = setting("GOOGLE_PLAY_SERVICE_ACCOUNT");
  const appStoreKey = setting("APP_STORE_PRIVATE_KEY");
  const anthropicKey = setting("ANTHROPIC_API_KEY");
  const elevenLabsKey = setting("ELEVENLABS_API_KEY");
  const agentId = setting("ELEVENLABS_AGENT_ID");
  return {
    isFree,
    sessionSecret: isFree ? "" : needed("SESSION_SECRET"),
    signInProviders,
    weeklyCredits: credits("PLAN_WEEKLY_CREDITS", weekly),
    trialWeeklyCredits: credits(
      "TRIAL_WEEKLY_CREDITS",
      setting("TRIAL_WEEKLY_CREDITS") ?? weekly,
    ),
    acceptsTestPurchases: setting("ACCEPT_TEST_PURCHASES") === "true",
    googlePlay: serviceAccount
      ? {
        package: needed("GOOGLE_PLAY_PACKAGE"),
        serviceAccount: JSON.parse(serviceAccount),
        tokenUrl: setting("GOOGLE_TOKEN_URL") ??
          "https://oauth2.googleapis.com/token",
        apiUrl: setting("GOOGLE_PLAY_API_URL") ??
          "https://androidpublisher.googleapis.com",
      }
      : undefined,
    appStore: appStoreKey
      ? {
        bundleId: needed("APPLE_BUNDLE_ID"),
        issuerId: needed("APP_STORE_ISSUER_ID"),
        keyId: needed("APP_STORE_KEY_ID"),
        // An .env file keeps a key on one line.
        privateKey: appStoreKey.replaceAll("\\n", "\n"),
        apiUrl: setting("APP_STORE_API_URL") ??
          "https://api.storekit.apple.com",
        sandboxApiUrl: setting("APP_STORE_SANDBOX_API_URL") ??
          "https://api.storekit-sandbox.apple.com",
        rootCertificate: APPLE_ROOT_CERTIFICATE,
      }
      : undefined,
    anthropic: anthropicKey
      ? {
        apiUrl: setting("ANTHROPIC_API_URL") ?? "https://api.anthropic.com",
        apiKey: anthropicKey,
      }
      : undefined,
    elevenLabs: elevenLabsKey && agentId
      ? {
        apiUrl: setting("ELEVENLABS_API_URL") ?? "https://api.elevenlabs.io",
        apiKey: elevenLabsKey,
        agentId,
      }
      : undefined,
  };
}
