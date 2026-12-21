use std::time::Duration;

use super::{HttpResponse, Transport};
use crate::{NijikaError, Result};

/// Reqwest transport, excluded from wasm32 even when the default feature is enabled.
#[derive(Debug, Clone, Default)]
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Transport for ReqwestTransport {
    async fn get(&self, url: &str, timeout: Duration) -> Result<HttpResponse> {
        let response = self
            .client
            .get(url)
            .timeout(timeout)
            .send()
            .await
            .map_err(native_error)?;
        let status = response.status().as_u16();
        let body = if response.status().is_success() {
            response.text().await.map_err(native_error)?
        } else {
            String::new()
        };
        Ok(HttpResponse { status, body })
    }

    async fn sleep(&self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

fn native_error(error: reqwest::Error) -> NijikaError {
    if error.is_timeout() {
        NijikaError::Timeout
    } else {
        NijikaError::Network
    }
}
