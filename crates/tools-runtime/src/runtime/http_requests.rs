//! A tool's page has no network: the app sends its HTTP requests, to the
//! domains it may go to (`external_domains`).

mod public_addresses;
mod sending;

pub use sending::HttpResponse;
pub(super) use sending::{CheckedHttpRequest, HttpRequestSender};

use tool::{ExternalDomain, Manifest, ToolId, api::HttpRequest};

use super::{
    ToolsRuntime,
    external_domains::{ExternalDomainAccess, ExternalDomainError},
};

impl ToolsRuntime {
    pub async fn send_http_request(
        &self,
        tool_id: ToolId,
        request: HttpRequest,
        allowed_for_now: &[ExternalDomain],
    ) -> Result<HttpResponse, ExternalDomainError> {
        let access = self
            .external_domain_access(tool_id, allowed_for_now)
            .await?;
        self.send_if_let(&access, request).await
    }

    pub async fn send_http_request_of_draft(
        &self,
        draft: &Manifest,
        request: HttpRequest,
        allowed_for_now: &[ExternalDomain],
    ) -> Result<HttpResponse, ExternalDomainError> {
        let access = Self::external_domain_access_of_draft(draft, allowed_for_now);
        self.send_if_let(&access, request).await
    }

    async fn send_if_let(
        &self,
        access: &ExternalDomainAccess<'_>,
        request: HttpRequest,
    ) -> Result<HttpResponse, ExternalDomainError> {
        let request = CheckedHttpRequest::check(request).map_err(ExternalDomainError::Failed)?;
        access.check(&request.domain)?;
        self.http_request_sender
            .send(request, |domain| access.check(domain))
            .await
    }
}

#[cfg(test)]
mod tests;
