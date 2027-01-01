//! What a tool's page has of the internet: the domains its manifest lists and
//! the person lets, whether it sends them requests (`http_requests`) or shows
//! their pages (`external_pages`). See `docs/external-domains.md`.

mod icons;

pub use icons::ExternalDomainIcon;

use std::collections::BTreeMap;

use reqwest::Url;
use serde::Serialize;
use tool::{ExternalDomain, ExternalDomainPurpose, Manifest, ToolId};

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{Permission, PersonalOp};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExternalDomainPermission {
    pub domain: ExternalDomain,
    pub purpose: ExternalDomainPurpose,
    /// None until the person decides.
    pub permission: Option<Permission>,
}

/// Answered with `set_external_domain_permission`, or by making the call
/// again with it among those `allowed_for_now`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExternalDomainToDecide {
    pub tool_name: String,
    pub domain: ExternalDomain,
    pub purpose: ExternalDomainPurpose,
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
pub enum ExternalDomainError {
    #[error("{0}")]
    Failed(String),
    #[error("the person has to decide first")]
    DecisionNeeded(ExternalDomainToDecide),
}

/// Where a tool may go now.
pub(super) struct ExternalDomainAccess<'a> {
    tool_name: String,
    listed: Vec<ExternalDomainPermission>,
    allowed_for_now: &'a [ExternalDomain],
}

impl ExternalDomainAccess<'_> {
    pub fn check(&self, domain: &ExternalDomain) -> Result<(), ExternalDomainError> {
        let Some(listed) = self.listed.iter().find(|listed| listed.domain == *domain) else {
            return Err(ExternalDomainError::Failed(format!(
                "{domain} is not among the externalDomains of the tool's manifest.json"
            )));
        };
        match listed.permission {
            Some(Permission::Granted) => Ok(()),
            Some(Permission::Denied) => Err(ExternalDomainError::Failed(format!(
                "the person does not let the tool connect to {domain}"
            ))),
            None if self.allowed_for_now.contains(domain) => Ok(()),
            None => Err(ExternalDomainError::DecisionNeeded(
                ExternalDomainToDecide {
                    tool_name: self.tool_name.clone(),
                    domain: domain.clone(),
                    purpose: listed.purpose.clone(),
                },
            )),
        }
    }
}

pub(super) fn parse_external_url(text: &str) -> Result<(Url, ExternalDomain), String> {
    let url = Url::parse(text).map_err(|error| format!("\"{text}\" is not a URL: {error}"))?;
    if url.scheme() != "https" {
        return Err("a tool connects only to URLs that begin with https://".to_string());
    }
    if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return Err("the URL must have no port, user or password".to_string());
    }
    let host = url.host_str().unwrap_or_default();
    let domain = host
        .parse()
        .map_err(|_| format!("\"{host}\" is not a domain on the internet"))?;
    Ok((url, domain))
}

impl ToolsRuntime {
    pub(super) async fn external_domain_access<'a>(
        &self,
        tool_id: ToolId,
        allowed_for_now: &'a [ExternalDomain],
    ) -> Result<ExternalDomainAccess<'a>, ExternalDomainError> {
        let tool = self.compiled_tool(tool_id).await;
        let tool = tool.map_err(|error| ExternalDomainError::Failed(error.to_string()))?;
        let manifest = tool.manifest().in_language_for(&self.preferred_languages());
        Ok(ExternalDomainAccess {
            listed: self.external_domain_permissions(tool_id, &manifest),
            tool_name: manifest.name,
            allowed_for_now,
        })
    }

    /// What the person says of a draft is not kept: they are asked each time
    /// it is edited, whatever they said of the tool.
    pub(super) fn external_domain_access_of_draft<'a>(
        &self,
        draft: &Manifest,
        allowed_for_now: &'a [ExternalDomain],
    ) -> ExternalDomainAccess<'a> {
        let draft = draft.in_language_for(&self.preferred_languages());
        ExternalDomainAccess {
            listed: with_permissions(&draft, &BTreeMap::new()),
            tool_name: draft.name,
            allowed_for_now,
        }
    }

    /// Told nothing but that the app asks: it is for the question of whether to
    /// let a tool connect to it.
    pub async fn external_domain_icon(
        &self,
        domain: &ExternalDomain,
    ) -> Option<ExternalDomainIcon> {
        icons::icon_of(&self.http_request_sender, domain).await
    }

    /// Of those the version it runs lists: a domain a new version adds is
    /// undecided, and one it no longer lists is out of its reach.
    pub(super) fn external_domain_permissions(
        &self,
        tool_id: ToolId,
        manifest: &Manifest,
    ) -> Vec<ExternalDomainPermission> {
        let personal = self.personal_space.contents();
        let personal = personal.borrow();
        let decided = personal.external_domain_permissions.get(&tool_id);
        with_permissions(manifest, decided.unwrap_or(&BTreeMap::new()))
    }

    pub async fn set_external_domain_permission(
        &self,
        tool_id: ToolId,
        domain: ExternalDomain,
        permission: Permission,
    ) -> Result<(), ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        let decided = PersonalOp::SetExternalDomainPermission {
            tool_id,
            domain,
            permission,
        };
        self.personal_space.publish(decided).await?;
        Ok(())
    }
}

fn with_permissions(
    manifest: &Manifest,
    decided: &BTreeMap<ExternalDomain, Permission>,
) -> Vec<ExternalDomainPermission> {
    let listed =
        manifest
            .external_domains
            .iter()
            .map(|(domain, purpose)| ExternalDomainPermission {
                domain: domain.clone(),
                purpose: purpose.clone(),
                permission: decided.get(domain).copied(),
            });
    listed.collect()
}
