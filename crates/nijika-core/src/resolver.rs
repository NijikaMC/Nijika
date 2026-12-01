//! Shared bounded-concurrency Maven queries. This is not transitive dependency resolution.
use crate::version::{is_stable, sort_by_version};
use crate::{MavenCoordinate, MavenMetadata, MavenPom, MavenRepository, NijikaError, Result};
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, future::Future, time::Duration};

/// Transport response; only successful responses have a body.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}
/// Platform boundary. get must enforce timeout over headers AND body and cancel on drop.
/// For non-2xx responses, return the status without waiting for the body.
/// Futures need not be Send, allowing browser Fetch without duplicating query logic.
pub trait Transport {
    fn get(&self, url: &str, timeout: Duration) -> impl Future<Output = Result<HttpResponse>>;
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()>;
}
/// Per-query concurrency and per-attempt deadline; retries apply only to transient failures.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QueryOptions {
    pub timeout_ms: u32,
    pub retries: u8,
    pub concurrency: usize,
}
impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            timeout_ms: 15_000,
            retries: 2,
            concurrency: 4,
        }
    }
}
impl QueryOptions {
    pub fn validate(&self) -> Result<()> {
        if !(1..=120_000).contains(&self.timeout_ms)
            || self.retries > 5
            || !(1..=64).contains(&self.concurrency)
        {
            return Err(NijikaError::InvalidConfig {
                message: "timeoutMs must be 1..120000, retries 0..5, concurrency 1..64".into(),
            });
        }
        Ok(())
    }
}
/// Exact original Maven version with all source repository IDs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MavenVersion {
    pub version: String,
    pub repositories: Vec<String>,
    pub stable: bool,
}
/// One repository's failure; URLs and authentication details are never included.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryError {
    pub repository: String,
    pub error: NijikaError,
}
/// Partial success is explicit; even all-repository failure retains individual diagnostics.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MavenQueryResult {
    pub coordinate: MavenCoordinate,
    pub versions: Vec<MavenVersion>,
    pub errors: Vec<RepositoryError>,
    pub successful_repositories: Vec<String>,
}
/// Stateless query engine. HTTP caching belongs to its transport/browser.
#[derive(Debug, Clone)]
pub struct Resolver<T> {
    transport: T,
    repositories: Vec<MavenRepository>,
    options: QueryOptions,
}
impl<T: Transport> Resolver<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            repositories: Vec::new(),
            options: QueryOptions::default(),
        }
    }
    pub fn set_options(&mut self, options: QueryOptions) -> Result<()> {
        options.validate()?;
        self.options = options;
        Ok(())
    }
    /// Adds a repository; duplicate IDs are rejected rather than silently replaced.
    pub fn add_repository(&mut self, repository: MavenRepository) -> Result<()> {
        repository.validate()?;
        if self.repositories.iter().any(|r| r.id == repository.id) {
            return Err(NijikaError::InvalidConfig {
                message: "duplicate repository id".into(),
            });
        }
        self.repositories.push(repository);
        self.repositories
            .sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
        Ok(())
    }
    pub fn repositories(&self) -> &[MavenRepository] {
        &self.repositories
    }
    fn repository(&self, id: &str) -> Result<&MavenRepository> {
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err(NijikaError::InvalidConfig {
                message: "invalid repository selector id".into(),
            });
        }
        self.repositories
            .iter()
            .find(|r| r.id == id && r.enabled)
            .ok_or_else(|| NijikaError::RepositoryNotFound { id: id.into() })
    }
    async fn request(&self, url: &str) -> Result<String> {
        let mut attempt = 0;
        loop {
            let result = match self
                .transport
                .get(url, Duration::from_millis(self.options.timeout_ms.into()))
                .await
            {
                Ok(response) if (200..300).contains(&response.status) => Ok(response.body),
                Ok(response) => Err(NijikaError::Http {
                    status: response.status,
                }),
                Err(error) => Err(error),
            };
            match result {
                Err(error) if attempt < self.options.retries && error.is_retryable() => {
                    self.transport
                        .sleep(Duration::from_millis(200_u64 << attempt))
                        .await;
                    attempt += 1;
                }
                result => return result,
            }
        }
    }
    /// Fetches metadata and verifies its kind and any coordinates it declares.
    pub async fn get_metadata(
        &self,
        repository: &str,
        coordinate: &MavenCoordinate,
    ) -> Result<MavenMetadata> {
        let url = self.repository(repository)?.metadata_url(coordinate)?;
        let metadata = MavenMetadata::parse(&self.request(&url).await?)?;
        validate_metadata(&metadata, coordinate)?;
        Ok(metadata)
    }
    /// Fetches a raw POM. No parent/BOM inheritance or dependency resolution is implied.
    pub async fn get_pom(
        &self,
        repository: &str,
        coordinate: &MavenCoordinate,
    ) -> Result<MavenPom> {
        let path = coordinate.pom_path()?;
        let url = self.repository(repository)?.path_url(&path)?;
        MavenPom::parse(&self.request(&url).await?)
    }
    /// Queries artifact-level versions, deduplicates exact strings, retaining all provenance.
    /// A version-bearing coordinate is rejected: use get_metadata for snapshot-level data.
    pub async fn get_versions(
        &self,
        coordinate: &MavenCoordinate,
        repository: Option<&str>,
    ) -> Result<MavenQueryResult> {
        coordinate.validate()?;
        if coordinate.version.is_some() {
            return Err(NijikaError::InvalidCoordinate {
                message: "version listing requires group:artifact".into(),
            });
        }
        let selected: Vec<_> = match repository {
            Some(id) => vec![self.repository(id)?],
            None => self.repositories.iter().filter(|r| r.enabled).collect(),
        };
        let mut replies = stream::iter(selected.iter().enumerate().map(
            |(index, repository)| async move {
                (
                    index,
                    repository.id.clone(),
                    self.get_metadata(&repository.id, coordinate).await,
                )
            },
        ))
        .buffer_unordered(self.options.concurrency)
        .collect::<Vec<_>>()
        .await;
        replies.sort_by_key(|(index, _, _)| *index);
        let mut versions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut errors = Vec::new();
        let mut successful_repositories = Vec::new();
        for (_, id, response) in replies {
            match response {
                Ok(metadata) => {
                    for version in metadata.versions() {
                        let sources = versions.entry(version.clone()).or_default();
                        if !sources.contains(&id) {
                            sources.push(id.clone());
                        }
                    }
                    successful_repositories.push(id);
                }
                Err(error) => errors.push(RepositoryError {
                    repository: id,
                    error,
                }),
            }
        }
        let mut versions: Vec<_> = versions
            .into_iter()
            .map(|(version, repositories)| MavenVersion {
                stable: is_stable(&version),
                version,
                repositories,
            })
            .collect();
        sort_by_version(&mut versions, |value| &value.version);
        Ok(MavenQueryResult {
            coordinate: coordinate.clone(),
            versions,
            errors,
            successful_repositories,
        })
    }
}

fn validate_metadata(metadata: &MavenMetadata, coordinate: &MavenCoordinate) -> Result<()> {
    let (group, artifact, version) = match (metadata, coordinate.version.as_deref()) {
        (MavenMetadata::Artifact(metadata), None) => (
            metadata.group_id.as_deref(),
            metadata.artifact_id.as_deref(),
            None,
        ),
        (MavenMetadata::Snapshot(metadata), Some(_)) => (
            metadata.group_id.as_deref(),
            metadata.artifact_id.as_deref(),
            metadata.version.as_deref(),
        ),
        _ => {
            return Err(crate::xml::error(
                "metadata kind does not match requested coordinate",
            ));
        }
    };
    if group.is_some_and(|group| group != coordinate.group_id)
        || artifact.is_some_and(|artifact| artifact != coordinate.artifact_id)
        || version.is_some_and(|version| Some(version) != coordinate.version.as_deref())
    {
        return Err(crate::xml::error(
            "metadata coordinates do not match request",
        ));
    }
    Ok(())
}

/// Reqwest transport, excluded from wasm32 even when the default feature is enabled.
#[cfg(all(feature = "native-http", not(target_arch = "wasm32")))]
#[derive(Debug, Clone, Default)]
pub struct ReqwestTransport {
    client: reqwest::Client,
}
#[cfg(all(feature = "native-http", not(target_arch = "wasm32")))]
impl ReqwestTransport {
    pub fn new() -> Self {
        Self::default()
    }
}
#[cfg(all(feature = "native-http", not(target_arch = "wasm32")))]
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
        tokio_sleep(duration).await;
    }
}
#[cfg(all(feature = "native-http", not(target_arch = "wasm32")))]
async fn tokio_sleep(duration: Duration) {
    tokio::time::sleep(duration).await;
}
#[cfg(all(feature = "native-http", not(target_arch = "wasm32")))]
fn native_error(error: reqwest::Error) -> NijikaError {
    if error.is_timeout() {
        NijikaError::Timeout
    } else {
        NijikaError::Network
    }
}
