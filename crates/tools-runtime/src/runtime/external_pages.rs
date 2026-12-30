//! The pages of external domains that tools show in a frame. Each is inside a
//! page of the app's, at an address in the tool's folder that is only there
//! once the person let its domain. See `docs/external-domains.md`.

use std::collections::HashMap;

use reqwest::Url;
use tool::{ExternalDomain, Manifest, ToolId};

use super::{
    ToolsRuntime,
    external_domains::{ExternalDomainAccess, ExternalDomainError, parse_external_url},
    locked,
};

/// Whoever has it can see the page, so nobody can guess it: a tool doesn't
/// learn what others were let.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExternalPageId(String);

impl ExternalPageId {
    fn new() -> Self {
        ExternalPageId(uuid::Uuid::new_v4().simple().to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalPage {
    pub url: String,
    /// The scheme and host of its domain, as a page's policy names them.
    pub source: String,
}

#[derive(Default)]
pub(super) struct OpenExternalPages(HashMap<ExternalPageId, OpenExternalPage>);

struct OpenExternalPage {
    page: ExternalPage,
    /// None for a draft's, which stay until the app ends.
    tool_id: Option<ToolId>,
}

impl OpenExternalPages {
    fn open(&mut self, page: ExternalPage, tool_id: Option<ToolId>) -> ExternalPageId {
        let id = ExternalPageId::new();
        self.0
            .insert(id.clone(), OpenExternalPage { page, tool_id });
        id
    }

    fn find(&self, id: &str) -> Option<&ExternalPage> {
        let open = self.0.get(&ExternalPageId(id.to_string()))?;
        Some(&open.page)
    }

    fn close_those_of(&mut self, tool_id: ToolId) {
        self.0.retain(|_, open| open.tool_id != Some(tool_id));
    }
}

impl ToolsRuntime {
    /// It stays open until the tool is closed.
    pub async fn open_external_page(
        &self,
        tool_id: ToolId,
        url: &str,
        allowed_for_now: &[ExternalDomain],
    ) -> Result<ExternalPageId, ExternalDomainError> {
        let access = self
            .external_domain_access(tool_id, allowed_for_now)
            .await?;
        let page = self.external_page_if_let(&access, url)?;
        Ok(locked(&self.external_pages).open(page, Some(tool_id)))
    }

    pub fn open_external_page_of_draft(
        &self,
        draft: &Manifest,
        url: &str,
        allowed_for_now: &[ExternalDomain],
    ) -> Result<ExternalPageId, ExternalDomainError> {
        let access = Self::external_domain_access_of_draft(draft, allowed_for_now);
        let page = self.external_page_if_let(&access, url)?;
        Ok(locked(&self.external_pages).open(page, None))
    }

    fn external_page_if_let(
        &self,
        access: &ExternalDomainAccess<'_>,
        url: &str,
    ) -> Result<ExternalPage, ExternalDomainError> {
        let (url, domain) = parse_external_url(url).map_err(ExternalDomainError::Failed)?;
        access.check(&domain)?;
        let url: Url = self.http_request_sender.url_to_connect_to(&url);
        Ok(ExternalPage {
            source: url.origin().ascii_serialization(),
            url: url.to_string(),
        })
    }

    pub fn external_page(&self, id: &str) -> Option<ExternalPage> {
        locked(&self.external_pages).find(id).cloned()
    }

    pub(super) fn close_external_pages(&self, tool_id: ToolId) {
        locked(&self.external_pages).close_those_of(tool_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        personal_space::Permission,
        testing::{Device, MemRelay, shopping_list},
    };

    const VIDEO: &str = "https://videos.example.org/embed/song?start=3";

    fn page_of(url: &str, source: &str) -> ExternalPage {
        ExternalPage {
            url: url.to_string(),
            source: source.to_string(),
        }
    }

    #[test]
    fn a_page_is_there_until_its_tool_is_closed() {
        let mut pages = OpenExternalPages::default();
        let page = page_of(VIDEO, "https://videos.example.org");
        let [songs, recipes] = [ToolId::of(b"songs"), ToolId::of(b"recipes")];
        let of_songs = pages.open(page.clone(), Some(songs));
        let of_recipes = pages.open(page.clone(), Some(recipes));
        assert_ne!(of_songs, of_recipes);
        assert_eq!(pages.find(of_songs.as_str()), Some(&page));
        assert_eq!(pages.find("another"), None);

        pages.close_those_of(songs);
        assert_eq!(pages.find(of_songs.as_str()), None);
        assert_eq!(pages.find(of_recipes.as_str()), Some(&page));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_page_opens_once_the_person_lets_its_domain() {
        let marta = Device::new(&MemRelay::default()).await;
        let songbook = shopping_list().external_domains(&["videos.example.org"]);
        let songs = marta.create(songbook).await;

        let undecided = marta.tools.open_external_page(songs, VIDEO, &[]).await;
        assert!(matches!(
            undecided,
            Err(ExternalDomainError::DecisionNeeded(_))
        ));
        let videos: ExternalDomain = "videos.example.org".parse().unwrap();
        let for_now = [videos.clone()];
        let opened = marta.tools.open_external_page(songs, VIDEO, &for_now).await;
        assert_eq!(
            marta.tools.external_page(opened.unwrap().as_str()),
            Some(page_of(VIDEO, "https://videos.example.org"))
        );

        let decide = async |permission| {
            let deciding =
                marta
                    .tools
                    .set_external_domain_permission(songs, videos.clone(), permission);
            deciding.await.unwrap();
        };
        decide(Permission::Granted).await;
        let opened = marta.tools.open_external_page(songs, VIDEO, &[]).await;
        assert!(opened.is_ok());
        for elsewhere in [
            "https://elsewhere.example.com/",
            "http://videos.example.org/",
            "https://videos.example.org:8443/",
        ] {
            let refused = marta.tools.open_external_page(songs, elsewhere, &[]).await;
            assert!(
                matches!(refused, Err(ExternalDomainError::Failed(_))),
                "{elsewhere}"
            );
        }
        decide(Permission::Denied).await;
        let refused = marta.tools.open_external_page(songs, VIDEO, &for_now).await;
        assert!(matches!(refused, Err(ExternalDomainError::Failed(_))));
        marta.close().await;
    }
}
