//! A tool's page has no network: what it reads from a site, the app reads for
//! it, from those its manifest lists and the person lets. See `docs/sites.md`.

mod fetching;
mod public_addresses;

pub use fetching::FetchedText;
pub(super) use fetching::SiteFetcher;

use std::collections::BTreeMap;

use serde::Serialize;
use tool::{Manifest, Site, ToolId, api::CallToSites};

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{Permission, PersonalOp};
use fetching::parse_address;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SitePermission {
    pub site: Site,
    /// None until the person decides.
    pub permission: Option<Permission>,
}

/// Answered with `set_sites_permission`, or by making the call again with them
/// as `sites_allowed_for_now`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SitesToDecide {
    pub tool_name: String,
    /// All those the tool lists that are not decided yet, to ask only once.
    pub sites: Vec<Site>,
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
pub enum CallToSitesError {
    #[error("{0}")]
    Failed(String),
    #[error("the person has to decide first")]
    DecisionNeeded(SitesToDecide),
}

impl ToolsRuntime {
    pub async fn call_to_sites(
        &self,
        tool_id: ToolId,
        call: CallToSites,
        allowed_for_now: &[Site],
    ) -> Result<FetchedText, CallToSitesError> {
        let tool = self.compiled_tool(tool_id).await;
        let tool = tool.map_err(|error| CallToSitesError::Failed(error.to_string()))?;
        let sites = self.site_permissions(tool_id, tool.manifest());
        self.fetch_if_let(tool.name(), &sites, call, allowed_for_now)
            .await
    }

    /// What the person says of a draft is not kept: they are asked each time
    /// it is edited, whatever they said of the tool.
    pub async fn call_to_sites_of_draft(
        &self,
        draft: &Manifest,
        call: CallToSites,
        allowed_for_now: &[Site],
    ) -> Result<FetchedText, CallToSitesError> {
        let undecided = with_permissions(draft, &BTreeMap::new());
        self.fetch_if_let(&draft.name, &undecided, call, allowed_for_now)
            .await
    }

    async fn fetch_if_let(
        &self,
        tool_name: &str,
        sites: &[SitePermission],
        call: CallToSites,
        allowed_for_now: &[Site],
    ) -> Result<FetchedText, CallToSitesError> {
        let CallToSites::FetchText { url } = call;
        let address = parse_address(&url).map_err(CallToSitesError::Failed)?;
        let is_let = |site: &SitePermission| {
            site.permission == Some(Permission::Granted) || allowed_for_now.contains(&site.site)
        };
        let Some(asked) = sites.iter().find(|listed| listed.site == address.site) else {
            return Err(CallToSitesError::Failed(format!(
                "{} is not among the sites in the tool's manifest.json",
                address.site
            )));
        };
        if !is_let(asked) {
            if asked.permission == Some(Permission::Denied) {
                return Err(CallToSitesError::Failed(format!(
                    "the person does not let the tool read from {}",
                    address.site
                )));
            }
            let undecided = sites
                .iter()
                .filter(|listed| listed.permission.is_none() && !is_let(listed));
            return Err(CallToSitesError::DecisionNeeded(SitesToDecide {
                tool_name: tool_name.to_string(),
                sites: undecided.map(|listed| listed.site.clone()).collect(),
            }));
        }
        let let_sites: Vec<Site> = sites
            .iter()
            .filter(|listed| is_let(listed))
            .map(|listed| listed.site.clone())
            .collect();
        let fetched = self.site_fetcher.fetch_text(address, &let_sites).await;
        fetched.map_err(CallToSitesError::Failed)
    }

    /// Of those the version it runs lists: a site a new version adds is
    /// undecided, and one it no longer lists is out of its reach.
    pub(super) fn site_permissions(
        &self,
        tool_id: ToolId,
        manifest: &Manifest,
    ) -> Vec<SitePermission> {
        let personal = self.personal_space.contents();
        let personal = personal.borrow();
        let decided = personal.site_permissions.get(&tool_id);
        with_permissions(manifest, decided.unwrap_or(&BTreeMap::new()))
    }

    pub async fn set_sites_permission(
        &self,
        tool_id: ToolId,
        sites: Vec<Site>,
        permission: Permission,
    ) -> Result<(), ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        let decided = PersonalOp::SetSitesPermission {
            tool_id,
            sites,
            permission,
        };
        self.personal_space.publish(decided).await?;
        Ok(())
    }
}

fn with_permissions(
    manifest: &Manifest,
    decided: &BTreeMap<Site, Permission>,
) -> Vec<SitePermission> {
    let listed = manifest.sites.iter().map(|site| SitePermission {
        site: site.clone(),
        permission: decided.get(site).copied(),
    });
    listed.collect()
}

#[cfg(test)]
mod tests;
