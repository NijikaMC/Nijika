//! Validated Maven repository descriptors.
use crate::{MavenCoordinate, NijikaError, Result};
use serde::{Deserialize, Serialize};
use url::Url;

/// A repository; larger priorities are queried first. Credentials are not accepted in URLs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MavenRepository {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub url: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub priority: i32,
}
fn enabled() -> bool {
    true
}
impl MavenRepository {
    /// Creates a normalized HTTP(S) repository without embedded authentication.
    pub fn new(id: impl Into<String>, url: impl Into<String>) -> Result<Self> {
        let mut repository = Self {
            id: id.into(),
            url: url.into(),
            name: None,
            enabled: true,
            priority: 0,
        };
        repository.validate()?;
        if !repository.url.ends_with('/') {
            repository.url.push('/');
        }
        Ok(repository)
    }
    /// Revalidates public fields, including deserialized configurations.
    pub fn validate(&self) -> Result<()> {
        if self.id.is_empty()
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err(NijikaError::InvalidConfig { message: "repository id must contain only ASCII letters, digits, hyphens, underscores or dots".into() });
        }
        let url = Url::parse(&self.url).map_err(|_| invalid_url())?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || self.url.chars().any(char::is_control)
        {
            return Err(invalid_url());
        }
        Ok(())
    }
    /// Builds the metadata URL only after validating both public models.
    pub fn metadata_url(&self, coordinate: &MavenCoordinate) -> Result<String> {
        self.path_url(&coordinate.metadata_path()?)
    }
    pub(crate) fn path_url(&self, path: &str) -> Result<String> {
        self.validate()?;
        let mut base = Url::parse(&self.url).map_err(|_| invalid_url())?;
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        base.join(path)
            .map(|url| url.to_string())
            .map_err(|_| invalid_url())
    }
}
fn invalid_url() -> NijikaError {
    NijikaError::InvalidConfig {
        message: "repository URL must be HTTP(S), without credentials, query or fragment".into(),
    }
}
