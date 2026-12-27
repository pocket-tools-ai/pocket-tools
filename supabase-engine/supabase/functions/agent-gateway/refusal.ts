// Said in fixed words: what went wrong underneath is logged, never told to
// whoever called.

const REFUSALS = {
  signed_out: [401, "sign in first"],
  sign_in_not_taken: [401, "that sign-in was not taken"],
  signers_unreachable: [502, "who signs people in could not be reached"],
  unpaid: [402, "no plan pays for this, or its credits are used up"],
  too_few_credits: [402, "the plan's credits left are too few for a call"],
  talks_not_paid_yet: [429, "earlier talks have not said yet what they cost"],
  plan_not_looked_up: [503, "the plan could not be looked up"],
  no_plans_from_that_store: [400, "no plans from that store here"],
  purchase_not_taken: [400, "the store knows of no such plan"],
  purchase_of_another_account: [409, "that plan is another account's"],
  too_many_purchases: [429, "too many plans handed over: try again later"],
  store_unreachable: [502, "the store could not be reached"],
  not_json: [400, "that is not the JSON object it should be"],
  too_large: [413, "that is too large"],
  only_text: [400, "the model may only be sent text"],
  charges_nobody: [404, "nobody signs in or pays here for now"],
  tools_the_provider_runs: [
    400,
    "the model may only be offered tools the phone runs itself, and the provider's web_search and web_fetch",
  ],
  coding_model_not_set_up: [503, "the coding model is not set up here"],
  coding_model_unreachable: [502, "the coding model could not be reached"],
  coding_model_refuses_the_gateway: [
    502,
    "the coding model is not set up right here",
  ],
  voice_not_set_up: [503, "voice is not set up here"],
  voice_model_unreachable: [502, "the voice model could not be reached"],
  not_found: [404, "there is nothing here"],
  broken: [500, "something went wrong here"],
} as const satisfies Record<string, readonly [number, string]>;

export type RefusalKind = keyof typeof REFUSALS;

export class Refusal extends Error {
  constructor(readonly kind: RefusalKind) {
    super(REFUSALS[kind][1]);
  }

  response(): Response {
    return Response.json({ error: this.message, kind: this.kind }, {
      status: REFUSALS[this.kind][0],
      // The Messages API's clients retry some of these statuses unless told
      // not to.
      headers: { "x-should-retry": "false" },
    });
  }
}
