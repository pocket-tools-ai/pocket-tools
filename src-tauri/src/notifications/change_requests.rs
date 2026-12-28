//! Change requests are the app's own, not a tool's: what their notifications say is worded here,
//! in the language the launcher's page shows.

use std::sync::Mutex;

use serde::Deserialize;
use tauri::{AppHandle, Manager, Url};
use tool::{OpHash, ToolId};
use tool_store::RequestState;
use tools_runtime::{ChangeRequestNews, ToolsRuntime};

use super::{NotifiedOperations, claim_notification_of, show_notification};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, specta::Type)]
pub enum Language {
    // The people this app is made for speak Catalan, as the page falls back to.
    #[default]
    #[serde(rename = "ca")]
    Catalan,
    #[serde(rename = "en")]
    English,
}

#[derive(Default)]
pub struct NotificationLanguage(Mutex<Language>);

impl NotificationLanguage {
    pub fn set(&self, language: Language) {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = language;
    }

    fn get(&self) -> Language {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Once per request and what happened to it, on this device.
pub async fn show_change_request_news(app: &AppHandle, tool_id: ToolId, news: ChangeRequestNews) {
    let change_request = news.change_request();
    let notified = app.state::<NotifiedOperations>();
    if !claim_notification_of(&notified, &change_request, claim_tag(&news)).await {
        return;
    }
    let tool_name = match app.state::<ToolsRuntime>().tool_info(tool_id).await {
        Ok(tool) => tool.manifest.map(|manifest| manifest.name),
        Err(error) => {
            log::warn!("{tool_id}, whose change request this is, can't be read: {error}");
            return;
        }
    };
    let body = body_of(&news, app.state::<NotificationLanguage>().get());
    let route = requests_route(tool_id, change_request);
    let title = tool_name.unwrap_or_default();
    show_notification(app, tool_id, &title, &body, route, None).await;
}

fn claim_tag(news: &ChangeRequestNews) -> &'static [u8] {
    match news {
        ChangeRequestNews::ArrivedToAnswer { .. } => b"arrived",
        ChangeRequestNews::MineAnswered {
            state: RequestState::Accepted,
            ..
        } => b"accepted",
        ChangeRequestNews::MineAnswered { .. } => b"declined",
    }
}

fn body_of(news: &ChangeRequestNews, language: Language) -> String {
    use Language::{Catalan, English};
    let quoted = |title: &str| match title.trim() {
        "" => String::new(),
        title => format!(" «{title}»"),
    };
    match news {
        ChangeRequestNews::ArrivedToAnswer { title, .. } => {
            let title = match title.trim() {
                "" => String::new(),
                title => format!(": «{title}»"),
            };
            match language {
                Catalan => format!("T'han proposat un canvi{title}"),
                English => format!("You've been proposed a change{title}"),
            }
        }
        ChangeRequestNews::MineAnswered { title, state, .. } => {
            let title = quoted(title);
            let is_accepted = *state == RequestState::Accepted;
            match (language, is_accepted) {
                (Catalan, true) => format!("S'ha acceptat la teva proposta{title}"),
                (Catalan, false) => format!("S'ha rebutjat la teva proposta{title}"),
                (English, true) => format!("Your proposal{title} was accepted"),
                (English, false) => format!("Your proposal{title} was declined"),
            }
        }
    }
}

/// The change requests' tab in the app, showing one; no page of `ui/src/routes.ts` has this path,
/// a tap on it is told to the page as an `OpenRequest::ChangeRequest`.
pub fn requests_route(tool_id: ToolId, change_request: OpHash) -> String {
    format!("/requests/?tool={tool_id}&request={change_request}")
}

pub fn parse_requests_route(route: &str) -> Option<(ToolId, OpHash)> {
    let page = Url::parse("app:/").ok()?.join(route).ok()?;
    if page.path() != "/requests/" {
        return None;
    }
    let value_of = |name: &str| {
        page.query_pairs()
            .find_map(|(key, value)| (key == name).then(|| value.into_owned()))
    };
    Some((
        value_of("tool")?.parse().ok()?,
        value_of("request")?.parse().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(title: &str, state: RequestState) -> ChangeRequestNews {
        ChangeRequestNews::MineAnswered {
            hash: OpHash::from([1; 32]),
            title: title.to_string(),
            state,
        }
    }

    fn arrived(title: &str) -> ChangeRequestNews {
        ChangeRequestNews::ArrivedToAnswer {
            hash: OpHash::from([1; 32]),
            title: title.to_string(),
        }
    }

    #[test]
    fn it_names_the_request_by_its_title_if_it_has_one() {
        use Language::{Catalan, English};
        let (accepted, declined) = (RequestState::Accepted, RequestState::Declined);
        let worded = [
            (
                answered("Fons vermell", accepted),
                Catalan,
                "S'ha acceptat la teva proposta «Fons vermell»",
            ),
            (
                answered("Fons vermell", declined),
                Catalan,
                "S'ha rebutjat la teva proposta «Fons vermell»",
            ),
            (
                answered("Fons vermell", accepted),
                English,
                "Your proposal «Fons vermell» was accepted",
            ),
            (
                answered("", declined),
                English,
                "Your proposal was declined",
            ),
            (
                answered(" ", accepted),
                Catalan,
                "S'ha acceptat la teva proposta",
            ),
            (
                arrived("Fons vermell"),
                Catalan,
                "T'han proposat un canvi: «Fons vermell»",
            ),
            (
                arrived("Fons vermell"),
                English,
                "You've been proposed a change: «Fons vermell»",
            ),
            (arrived(""), Catalan, "T'han proposat un canvi"),
        ];
        for (news, language, expected) in worded {
            assert_eq!(body_of(&news, language), expected);
        }
    }

    #[test]
    fn an_answer_is_claimed_apart_from_the_request_arriving() {
        let tags = [
            claim_tag(&arrived("")),
            claim_tag(&answered("", RequestState::Accepted)),
            claim_tag(&answered("", RequestState::Declined)),
        ];
        assert_ne!(tags[0], tags[1]);
        assert_ne!(tags[1], tags[2]);
    }

    #[test]
    fn a_tap_on_it_names_the_request() {
        let (tool_id, change_request) = (ToolId::from([2; 32]), OpHash::from([3; 32]));
        let route = requests_route(tool_id, change_request);
        assert_eq!(
            parse_requests_route(&route),
            Some((tool_id, change_request))
        );
        assert_eq!(parse_requests_route(&format!("/tool/{tool_id}/")), None);
    }
}
