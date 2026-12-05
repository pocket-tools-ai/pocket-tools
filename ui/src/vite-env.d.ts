/// <reference types="vite/client" />

interface ImportMetaEnv {
	/** Empty when .env.local had no key at build time. */
	readonly GEMINI_API_KEY: string;
	readonly E2E_BUILD: boolean;
}
