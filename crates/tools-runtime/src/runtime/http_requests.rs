//! A tool's page has no network: the app sends its HTTP requests, to the
//! domains its manifest lists and the person lets. See `docs/http-requests.md`.

mod icons;
mod public_addresses;
mod sending;

pub use icons::HttpRequestDomainIcon;
pub(super) use sending::HttpRequestSender;
pub use sending::HttpResponse;

use std::collections::BTreeMap;

use serde::Serialize;
use tool::{HttpRequestDomain, HttpRequestPurpose, Manifest, ToolId, api::HttpRequest};

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{Permission, PersonalOp};
use sending::CheckedHttpRequest;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct HttpRequestDomainPermission {
    pub domain: HttpRequestDomain,
    pub purpose: HttpRequestPurpose,
    /// None until the person decides.
    pub permission: Option<Permission>,
}

/// Answered with `set_http_request_domain_permission`, or by making the call
/// again with it among those `allowed_for_now`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct HttpRequestDomainToDecide {
    pub tool_name: String,
    pub domain: HttpRequestDomain,
    pub purpose: HttpRequestPurpose,
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
pub enum HttpRequestError {
    #[error("{0}")]
    Failed(String),
    #[error("the person has to decide first")]
    DecisionNeeded(HttpRequestDomainToDecide),
}

impl ToolsRuntime {
    pub async fn send_http_request(
        &self,
        tool_id: ToolId,
        request: HttpRequest,
        allowed_for_now: &[HttpRequestDomain],
    ) -> Result<HttpResponse, HttpRequestError> {
        let tool = self.compiled_tool(tool_id).await;
        let tool = tool.map_err(|error| HttpRequestError::Failed(error.to_string()))?;
        let domains = self.http_request_domain_permissions(tool_id, tool.manifest());
        self.send_if_let(tool.name(), &domains, request, allowed_for_now)
            .await
    }

    /// What the person says of a draft is not kept: they are asked each time
    /// it is edited, whatever they said of the tool.
    pub async fn send_http_request_of_draft(
        &self,
        draft: &Manifest,
        request: HttpRequest,
        allowed_for_now: &[HttpRequestDomain],
    ) -> Result<HttpResponse, HttpRequestError> {
        let undecided = with_permissions(draft, &BTreeMap::new());
        self.send_if_let(&draft.name, &undecided, request, allowed_for_now)
            .await
    }

    async fn send_if_let(
        &self,
        tool_name: &str,
        domains: &[HttpRequestDomainPermission],
        request: HttpRequest,
        allowed_for_now: &[HttpRequestDomain],
    ) -> Result<HttpResponse, HttpRequestError> {
        let request = CheckedHttpRequest::check(request).map_err(HttpRequestError::Failed)?;
        let is_let = |listed: &HttpRequestDomainPermission| match listed.permission {
            Some(permission) => permission == Permission::Granted,
            None => allowed_for_now.contains(&listed.domain),
        };
        let Some(asked) = domains
            .iter()
            .find(|listed| listed.domain == request.domain)
        else {
            return Err(HttpRequestError::Failed(format!(
                "{} is not among the httpRequestDomains of the tool's manifest.json",
                request.domain
            )));
        };
        if !is_let(asked) {
            if asked.permission == Some(Permission::Denied) {
                return Err(HttpRequestError::Failed(format!(
                    "the person does not let the tool send requests to {}",
                    request.domain
                )));
            }
            return Err(HttpRequestError::DecisionNeeded(
                HttpRequestDomainToDecide {
                    tool_name: tool_name.to_string(),
                    domain: request.domain,
                    purpose: asked.purpose.clone(),
                },
            ));
        }
        let allowed_domains: Vec<HttpRequestDomain> = domains
            .iter()
            .filter(|listed| is_let(listed))
            .map(|listed| listed.domain.clone())
            .collect();
        let sending = self
            .http_request_sender
            .send(request, |domain| allowed_domains.contains(domain));
        sending.await.map_err(HttpRequestError::Failed)
    }

    /// Told nothing but that the app asks: it is for the question of whether to
    /// let a tool connect to it.
    pub async fn http_request_domain_icon(
        &self,
        domain: &HttpRequestDomain,
    ) -> Option<HttpRequestDomainIcon> {
        icons::icon_of(&self.http_request_sender, domain).await
    }

    /// Of those the version it runs lists: a domain a new version adds is
    /// undecided, and one it no longer lists is out of its reach.
    pub(super) fn http_request_domain_permissions(
        &self,
        tool_id: ToolId,
        manifest: &Manifest,
    ) -> Vec<HttpRequestDomainPermission> {
        let personal = self.personal_space.contents();
        let personal = personal.borrow();
        let decided = personal.http_request_domain_permissions.get(&tool_id);
        with_permissions(manifest, decided.unwrap_or(&BTreeMap::new()))
    }

    pub async fn set_http_request_domain_permission(
        &self,
        tool_id: ToolId,
        domain: HttpRequestDomain,
        permission: Permission,
    ) -> Result<(), ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        let decided = PersonalOp::SetHttpRequestDomainPermission {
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
    decided: &BTreeMap<HttpRequestDomain, Permission>,
) -> Vec<HttpRequestDomainPermission> {
    let listed = manifest
        .http_request_domains
        .iter()
        .map(|(domain, purpose)| HttpRequestDomainPermission {
            domain: domain.clone(),
            purpose: purpose.clone(),
            permission: decided.get(domain).copied(),
        });
    listed.collect()
}

#[cfg(test)]
mod tests;
