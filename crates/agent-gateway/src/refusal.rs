//! What the gateway refuses a call with. Each refusal is said in fixed
//! words and named by its kind: what went wrong underneath is logged here,
//! and never told to whoever called.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refusal {
    SignedOut,
    SignInNotTaken,
    SignersUnreachable,
    Unpaid,
    TooFewCredits,
    EarlierCallUnpaid,
    PlanNotCharged,
    PlanNotLookedUp,
    NoPlansFromThatStore,
    PurchaseNotTaken,
    ChargesNobody,
    CallNotAnObject,
    ToolsTheProviderRuns,
    CodingModelNotSetUp,
    CodingModelUnreachable,
    CodingModelRefusesTheGateway,
    VoiceNotSetUp,
    VoiceModelUnreachable,
    TalkDidNotBegin,
    NotSaidInATalk,
}

impl Refusal {
    pub fn status(self) -> StatusCode {
        match self {
            Refusal::SignedOut | Refusal::SignInNotTaken => StatusCode::UNAUTHORIZED,
            Refusal::Unpaid | Refusal::TooFewCredits => StatusCode::PAYMENT_REQUIRED,
            Refusal::NoPlansFromThatStore
            | Refusal::CallNotAnObject
            | Refusal::ToolsTheProviderRuns
            | Refusal::TalkDidNotBegin
            | Refusal::NotSaidInATalk => StatusCode::BAD_REQUEST,
            Refusal::ChargesNobody => StatusCode::NOT_FOUND,
            Refusal::SignersUnreachable
            | Refusal::PurchaseNotTaken
            | Refusal::CodingModelUnreachable
            | Refusal::CodingModelRefusesTheGateway
            | Refusal::VoiceModelUnreachable => StatusCode::BAD_GATEWAY,
            Refusal::EarlierCallUnpaid
            | Refusal::PlanNotCharged
            | Refusal::PlanNotLookedUp
            | Refusal::CodingModelNotSetUp
            | Refusal::VoiceNotSetUp => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Refusal::SignedOut => "sign in first",
            Refusal::SignInNotTaken => "that sign-in was not taken",
            Refusal::SignersUnreachable => "who signs people in could not be reached",
            Refusal::Unpaid => "no plan pays for this, or its credits are used up",
            Refusal::TooFewCredits => "the plan's credits left are too few for a call",
            Refusal::EarlierCallUnpaid => "an earlier call is not paid for yet",
            Refusal::PlanNotCharged => "the plan could not be charged",
            Refusal::PlanNotLookedUp => "the plan could not be looked up",
            Refusal::NoPlansFromThatStore => "no plans from that store here",
            Refusal::PurchaseNotTaken => "the purchase was not taken",
            Refusal::ChargesNobody => "this gateway charges nobody: there is nothing to sign in to",
            Refusal::CallNotAnObject => "a call is a JSON object",
            Refusal::ToolsTheProviderRuns => {
                "the model may only be offered tools the phone runs itself, and the provider's web_search and web_fetch"
            }
            Refusal::CodingModelNotSetUp => "the coding model is not set up on this gateway",
            Refusal::CodingModelUnreachable => "the coding model could not be reached",
            Refusal::CodingModelRefusesTheGateway => {
                "the coding model is not set up right on this gateway"
            }
            Refusal::VoiceNotSetUp => "voice is not set up on this gateway",
            Refusal::VoiceModelUnreachable => "the voice model could not be reached",
            Refusal::TalkDidNotBegin => {
                "a talk begins with its session, then its session.update, each as JSON"
            }
            Refusal::NotSaidInATalk => "that can't be said in a talk",
        }
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let body = json!({ "error": self.message(), "kind": self });
        // The Messages API's clients ask again on some of these statuses
        // unless told not to: asking again changes nothing here.
        let not_again = [("x-should-retry", "false")];
        (self.status(), not_again, Json(body)).into_response()
    }
}
