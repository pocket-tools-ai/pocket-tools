/** A credit is a hundredth of a cent of what the models cost us. */
const CREDITS_PER_DOLLAR = 10_000;

export const creditsForDollars = (dollars: number) =>
  Math.ceil(dollars * CREDITS_PER_DOLLAR);

export type CodingUsage = {
  input_tokens: number;
  cache_creation_input_tokens: number;
  one_hour_cache_creation_input_tokens: number;
  cache_read_input_tokens: number;
  output_tokens: number;
  web_searches: number;
};

export const NO_USAGE: CodingUsage = {
  input_tokens: 0,
  cache_creation_input_tokens: 0,
  one_hour_cache_creation_input_tokens: 0,
  cache_read_input_tokens: 0,
  output_tokens: 0,
  web_searches: 0,
};

export const CODING_MODEL = "claude-sonnet-5-6";

const DOLLARS_PER_MILLION: CodingUsage = {
  input_tokens: 2,
  // For the five minutes a cache is kept.
  cache_creation_input_tokens: 2.5,
  // On top of that: they are counted among the others too.
  one_hour_cache_creation_input_tokens: 1.5,
  cache_read_input_tokens: 0.1,
  output_tokens: 10,
  web_searches: 10_000,
};

export const CREDITS_PER_OUTPUT_TOKEN = DOLLARS_PER_MILLION.output_tokens *
  CREDITS_PER_DOLLAR / 1_000_000;

export function creditsForUsage(usage: CodingUsage): number {
  const kinds = Object.keys(DOLLARS_PER_MILLION) as (keyof CodingUsage)[];
  const dollarsTimesMillion = kinds.reduce(
    (sum, kind) => sum + usage[kind] * DOLLARS_PER_MILLION[kind],
    0,
  );
  return creditsForDollars(dollarsTimesMillion / 1_000_000);
}
