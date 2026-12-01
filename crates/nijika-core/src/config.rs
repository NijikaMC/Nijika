//! JSON-driven repositories and dependency query rules. No ecosystem endpoints are hardcoded.
use crate::minecraft::MinecraftVersionStrategy;
use crate::{MavenCoordinate, MavenRepository, NijikaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// One named dependency rule, scoped to a configured repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyConfig {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub group: String,
    pub artifact: String,
    pub repository: String,
    #[serde(default)]
    pub strategy: MinecraftVersionStrategy,
    #[serde(default)]
    pub pattern: Option<String>,
}
/// Frontend-loadable configuration; use from_json to parse and validate atomically.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NijikaConfig {
    #[serde(default)]
    pub repositories: Vec<MavenRepository>,
    #[serde(default)]
    pub dependencies: Vec<DependencyConfig>,
}
impl NijikaConfig {
    /// Deserializes and validates repository references and matching patterns.
    pub fn from_json(json: &str) -> Result<Self> {
        let config: Self = serde_json::from_str(json).map_err(|_| NijikaError::InvalidConfig {
            message: "invalid configuration JSON".into(),
        })?;
        config.validate()?;
        Ok(config)
    }
    /// Validates manually constructed or independently deserialized models.
    pub fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        for repository in &self.repositories {
            repository.validate()?;
            if !ids.insert(&repository.id) {
                return Err(invalid("duplicate repository id"));
            }
        }
        let mut dependencies = HashSet::new();
        for dependency in &self.dependencies {
            if dependency.id.is_empty() || !dependencies.insert(&dependency.id) {
                return Err(invalid("empty or duplicate dependency id"));
            }
            MavenCoordinate::new(&dependency.group, &dependency.artifact, None)?;
            if !ids.contains(&dependency.repository) {
                return Err(invalid("dependency refers to an unknown repository"));
            }
            crate::minecraft::filter_minecraft_versions(
                &[],
                "1.21.1",
                dependency.strategy,
                dependency.pattern.as_deref(),
            )?;
        }
        Ok(())
    }
    /// Looks up a named rule, preserving its explicitly selected repository.
    pub fn dependency(&self, id: &str) -> Result<&DependencyConfig> {
        self.dependencies
            .iter()
            .find(|d| d.id == id)
            .ok_or_else(|| invalid("unknown dependency id"))
    }
}
fn invalid(message: &str) -> NijikaError {
    NijikaError::InvalidConfig {
        message: message.into(),
    }
}
