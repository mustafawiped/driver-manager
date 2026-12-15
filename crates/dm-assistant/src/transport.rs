//! How a request body reaches the Messages API: the [`Transport`] trait, and its
//! production implementation over the allow-listed `dm-net` client ([`NetTransport`]).
//! Tests use a fake that replays recorded-style event streams.

use async_trait::async_trait;
use dm_core::ts;
use dm_core::{
    error::AppError,
    ipc::{AllowedHost, HostPurpose},
};
use dm_net::{
    AllowList, CancelSignal, HostLimits, NetClient, NetConfig, NetError, Request, RetryPolicy,
    SecretValue, StreamResponse, Url,
};

use crate::{
    api::{API_VERSION, BETA_HEADER, MESSAGES_URL},
    key::ApiKey,
};

/// The body of an answer, chunk by chunk.
#[async_trait]
pub trait ChunkSource: Send {
    /// The next chunk; `Ok(None)` at the end.
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, NetError>;
}

/// One answer: the final HTTP status, then the event stream (2xx) or the error body.
pub struct Reply {
    pub status: u16,
    pub body: ReplyBody,
}

pub enum ReplyBody {
    Stream(Box<dyn ChunkSource>),
    /// The (capped) body of a non-2xx answer.
    Error(Vec<u8>),
}

/// Sends one Messages API request. The key is passed per call and never kept.
#[async_trait]
pub trait Transport: Send + Sync {
    /// `body` is the serialized JSON request. Retries of 429 and 5xx answers happen
    /// inside, before any stream byte is read; a non-2xx [`Reply`] is the final answer.
    /// `cancel` ends the request and its stream with `NetError::Cancelled`.
    async fn send(
        &self,
        body: Vec<u8>,
        key: &ApiKey,
        cancel: CancelSignal,
    ) -> Result<Reply, NetError>;
}

#[async_trait]
impl ChunkSource for StreamResponse {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, NetError> {
        self.chunk().await
    }
}

/// The production transport: `dm-net` with the allow-list's `assistant` rows only, HTTPS,
/// no redirects, up to 3 attempts (2 retries) honouring `Retry-After` up to a minute.
#[derive(Debug, Clone)]
pub struct NetTransport {
    client: NetClient,
    url: Url,
}

impl NetTransport {
    /// `rows` is the compiled-in allow-list; only its `assistant` rows are used.
    pub fn new(rows: &[AllowedHost]) -> Result<Self, AppError> {
        let allow = AllowList::for_purpose(rows, HostPurpose::Assistant)
            .map_err(|e| crate::api::net_error(&e))?;
        let config = NetConfig {
            label: "assistant",
            retry: RetryPolicy {
                max_attempts: 3,
                max_retry_after: std::time::Duration::from_secs(60),
                ..RetryPolicy::default()
            },
            default_limits: HostLimits::new(
                1,
                std::time::Duration::ZERO,
                std::time::Duration::ZERO,
            ),
            ..NetConfig::default()
        };
        let client = NetClient::new(allow, config).map_err(|e| crate::api::net_error(&e))?;
        let url = Url::parse(MESSAGES_URL).map_err(|e| {
            AppError::new(
                dm_core::error::ErrorCode::Internal,
                ts!(tr: "Asistanın adresi geçersiz.", en: "The assistant's address is not valid."),
            )
            .with_detail(e.to_string())
        })?;
        Ok(Self { client, url })
    }
}

#[async_trait]
impl Transport for NetTransport {
    async fn send(
        &self,
        body: Vec<u8>,
        key: &ApiKey,
        cancel: CancelSignal,
    ) -> Result<Reply, NetError> {
        let request = Request::post_json(self.url.clone(), body)
            .purpose(HostPurpose::Assistant)
            .accept("text/event-stream")
            .header("anthropic-version", API_VERSION)
            .header("anthropic-beta", BETA_HEADER)
            .secret_header("x-api-key", SecretValue::new(key.expose()));
        let response = self.client.send_stream(request, cancel).await?;
        let status = response.status();
        let body = if response.is_success() {
            ReplyBody::Stream(Box::new(response))
        } else {
            ReplyBody::Error(response.error_body().to_vec())
        };
        Ok(Reply { status, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_production_transport_uses_only_the_assistant_rows() {
        let rows = vec![
            AllowedHost {
                host: "api.anthropic.com".into(),
                source: None,
                purpose: HostPurpose::Assistant,
                verified: true,
            },
            AllowedHost {
                host: "www.catalog.update.microsoft.com".into(),
                source: Some(dm_core::ids::SourceId::MicrosoftUpdateCatalog),
                purpose: HostPurpose::Metadata,
                verified: false,
            },
        ];
        let transport = NetTransport::new(&rows).unwrap();
        let hosts: Vec<_> = transport.client.allow_list().hosts().collect();
        assert_eq!(hosts, vec![("api.anthropic.com", HostPurpose::Assistant)]);
        assert_eq!(transport.client.config().label, "assistant");
        assert_eq!(transport.client.config().retry.max_attempts, 3);
    }

    #[tokio::test]
    async fn without_an_assistant_row_nothing_is_sent() {
        let transport = NetTransport::new(&[]).unwrap();
        let key = ApiKey::parse("sk-ant-test").unwrap();
        let (_tx, rx) = tokio::sync::watch::channel(false);
        let err = transport
            .send(b"{}".to_vec(), &key, rx)
            .await
            .err()
            .unwrap();
        assert!(matches!(err, NetError::Blocked { .. }), "{err}");
    }
}
