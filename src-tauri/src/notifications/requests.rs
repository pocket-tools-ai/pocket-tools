//! Requests, to change a tool or to be its author, are the app's own, not a tool's: what their notifications say is worded here,
//! in the language the launcher's page shows.

use std::sync::Mutex;

use serde::Deserialize;
use tauri::{AppHandle, Manager, Url};
use tool::{OpHash, ToolId};
use tool_store::RequestState;
use tools_runtime::{RequestNews, ToolsRuntime, ToolsRuntimeError};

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

impl Language {
    /// For when the page has not run to say which it shows.
    #[cfg(target_os = "android")]
    pub fn of_the_device() -> Self {
        match crate::i18n::language_of_the_device() {
            crate::i18n::ENGLISH => Language::English,
            _ => Language::Catalan,
        }
    }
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

    pub fn get(&self) -> Language {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Once per request and what happened to it, on this device.
pub async fn show_request_news(app: &AppHandle, tool_id: ToolId, news: RequestNews) {
    if !claim_request_news(&app.state::<NotifiedOperations>(), &news).await {
        return;
    }
    let language = app.state::<NotificationLanguage>().get();
    match notification_of(&app.state::<ToolsRuntime>(), tool_id, &news, language).await {
        Ok(NotificationOfRequest { title, body, route }) => {
            show_notification(app, tool_id, &title, &body, route, None).await
        }
        Err(error) => log::warn!("{tool_id}, whose request this is, can't be read: {error}"),
    }
}

/// False if it was claimed before.
pub async fn claim_request_news(notified: &NotifiedOperations, news: &RequestNews) -> bool {
    claim_notification_of(notified, &news.request_hash(), claim_tag(news)).await
}

pub struct NotificationOfRequest {
    pub title: String,
    pub body: String,
    /// What a tap on it opens in the app.
    pub route: String,
}

pub async fn notification_of(
    tools: &ToolsRuntime,
    tool_id: ToolId,
    news: &RequestNews,
    language: Language,
) -> Result<NotificationOfRequest, ToolsRuntimeError> {
    let manifest = tools.tool_info(tool_id).await?.manifest;
    Ok(NotificationOfRequest {
        title: manifest.map(|manifest| manifest.name).unwrap_or_default(),
        body: body_of(news, language),
        route: match news {
            RequestNews::AuthorshipRequested { .. } => authors_route(tool_id),
            _ => requests_route(tool_id, news.request_hash()),
        },
    })
}

fn claim_tag(news: &RequestNews) -> &'static [u8] {
    match news {
        RequestNews::ChangeRequested { .. } | RequestNews::AuthorshipRequested { .. } => b"arrived",
        RequestNews::MyChangeAnswered {
            state: RequestState::Accepted,
            ..
        } => b"accepted",
        RequestNews::MyChangeAnswered { .. } => b"declined",
    }
}

fn body_of(news: &RequestNews, language: Language) -> String {
    use Language::{Catalan, English};
    let quoted = |title: &str| match title.trim() {
        "" => String::new(),
        title => format!(" «{title}»"),
    };
    match news {
        RequestNews::ChangeRequested { title, .. } => {
            let title = match title.trim() {
                "" => String::new(),
                title => format!(": «{title}»"),
            };
            match language {
                Catalan => format!("T'han proposat un canvi{title}"),
                English => format!("You've been proposed a change{title}"),
            }
        }
        RequestNews::AuthorshipRequested { name, .. } => match language {
            Catalan => format!("{name} vol ser autor d'aquesta eina"),
            English => format!("{name} wants to be an author of this tool"),
        },
        RequestNews::MyChangeAnswered { title, state, .. } => {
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

/// The page that `ui/src/routes.ts` has for a tool's authors, where the request is answered.
fn authors_route(tool_id: ToolId) -> String {
    format!("/tool/{tool_id}/authors/")
}

pub fn parse_authors_route(route: &str) -> Option<ToolId> {
    let tool_id = route.strip_prefix("/tool/")?.strip_suffix("/authors/")?;
    tool_id.parse().ok()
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

    fn answered(title: &str, state: RequestState) -> RequestNews {
        RequestNews::MyChangeAnswered {
            hash: OpHash::from([1; 32]),
            title: title.to_string(),
            state,
        }
    }

    fn arrived(title: &str) -> RequestNews {
        RequestNews::ChangeRequested {
            hash: OpHash::from([1; 32]),
            title: title.to_string(),
        }
    }

    fn wants_to_be_author(name: &str) -> RequestNews {
        RequestNews::AuthorshipRequested {
            hash: OpHash::from([1; 32]),
            name: name.to_string(),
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
            (
                wants_to_be_author("Joan"),
                Catalan,
                "Joan vol ser autor d'aquesta eina",
            ),
            (
                wants_to_be_author("Joan"),
                English,
                "Joan wants to be an author of this tool",
            ),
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

    #[test]
    fn a_tap_on_who_wants_to_be_an_author_names_the_tool() {
        let tool_id = ToolId::from([2; 32]);
        assert_eq!(parse_authors_route(&authors_route(tool_id)), Some(tool_id));
        for elsewhere in [format!("/tool/{tool_id}/"), "/tool/x/authors/".to_string()] {
            assert_eq!(parse_authors_route(&elsewhere), None);
        }
    }
}
