//! Validated Maven coordinates and repository-relative paths.
use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{NijikaError, Result};

/// A Maven coordinate. Public/deserialized fields are revalidated whenever a path is built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MavenCoordinate {
    pub group_id: String,
    pub artifact_id: String,
    pub version: Option<String>,
}

impl MavenCoordinate {
    pub fn new(
        group: impl Into<String>,
        artifact: impl Into<String>,
        version: Option<String>,
    ) -> Result<Self> {
        let coordinate = Self {
            group_id: group.into(),
            artifact_id: artifact.into(),
            version,
        };
        coordinate.validate()?;
        Ok(coordinate)
    }

    /// Accepts ASCII Maven identifiers, not paths, URL escapes, expressions, or version ranges.
    /// Group segments cannot be empty; each component rejects traversal and control characters.
    pub fn validate(&self) -> Result<()> {
        if !self.group_id.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        }) {
            return Err(invalid(
                "groupId must contain nonempty dot-separated ASCII identifier segments",
            ));
        }
        validate_component(&self.artifact_id, "artifactId", false)?;
        if let Some(version) = &self.version {
            validate_component(version, "version", true)?;
        }
        Ok(())
    }

    /// Builds artifact-level metadata, or version-level metadata when a version is supplied.
    pub fn metadata_path(&self) -> Result<String> {
        self.validate()?;
        let group = self.group_id.replace('.', "/");
        Ok(match &self.version {
            Some(version) => format!("{group}/{}/{version}/maven-metadata.xml", self.artifact_id),
            None => format!("{group}/{}/maven-metadata.xml", self.artifact_id),
        })
    }

    /// Builds the literal POM path. Timestamped snapshot resolution is a separate operation.
    pub fn pom_path(&self) -> Result<String> {
        self.validate()?;
        let version = self
            .version
            .as_deref()
            .ok_or_else(|| invalid("a version is required for a POM path"))?;
        Ok(format!(
            "{}/{}/{}/{}-{}.pom",
            self.group_id.replace('.', "/"),
            self.artifact_id,
            version,
            self.artifact_id,
            version
        ))
    }
}

fn invalid(message: impl Into<String>) -> NijikaError {
    NijikaError::InvalidCoordinate {
        message: message.into(),
    }
}

fn validate_component(value: &str, field: &str, plus: bool) -> Result<()> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || !value.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-') || (plus && b == b'+')
        })
    {
        return Err(invalid(format!(
            "{field} must be a nonempty safe ASCII Maven component"
        )));
    }
    Ok(())
}

impl FromStr for MavenCoordinate {
    type Err = NijikaError;

    fn from_str(input: &str) -> Result<Self> {
        let mut parts = input.split(':');
        let group = parts.next().unwrap_or_default();
        let artifact = parts
            .next()
            .ok_or_else(|| invalid("expected groupId:artifactId[:version]"))?;
        let version = parts.next().map(str::to_owned);
        if parts.next().is_some() {
            return Err(invalid("expected groupId:artifactId[:version]"));
        }
        Self::new(group, artifact, version)
    }
}

impl fmt::Display for MavenCoordinate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.group_id, self.artifact_id)?;
        if let Some(version) = &self.version {
            write!(formatter, ":{version}")?;
        }
        Ok(())
    }
}
