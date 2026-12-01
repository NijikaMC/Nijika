//! Artifact-level and version-level Maven metadata, without inventing missing latest/release values.
use serde::{Deserialize, Serialize};

use crate::{
    Result,
    xml::{self, Node},
};

/// The document level is explicit in serialized JSON (`kind: artifact | snapshot`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MavenMetadata {
    Artifact(ArtifactMetadata),
    Snapshot(SnapshotMetadata),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactMetadata {
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    pub latest: Option<String>,
    pub release: Option<String>,
    pub versions: Vec<String>,
    pub last_updated: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMetadata {
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    pub version: Option<String>,
    pub last_updated: Option<String>,
    pub snapshot: Option<Snapshot>,
    pub snapshot_versions: Vec<SnapshotVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub timestamp: Option<String>,
    pub build_number: Option<u64>,
    pub local_copy: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotVersion {
    pub extension: Option<String>,
    pub classifier: Option<String>,
    pub value: Option<String>,
    pub updated: Option<String>,
}

impl MavenMetadata {
    /// Parses raw metadata, accepting unknown fields but rejecting malformed or ambiguous known fields.
    /// Version-level documents are recognized by `version`, `snapshot`, or `snapshotVersions`.
    pub fn parse(input: &str) -> Result<Self> {
        let root = xml::parse(
            input,
            "metadata",
            &[
                "http://maven.apache.org/METADATA/1.0.0",
                "http://maven.apache.org/METADATA/1.0.1",
                "http://maven.apache.org/METADATA/1.1.0",
            ],
        )?;
        let group_id = root.optional("groupId")?;
        let artifact_id = root.optional("artifactId")?;
        let version = root.optional("version")?;
        let versioning = root.child("versioning")?;
        let last_updated = versioning
            .map(|node| node.optional("lastUpdated"))
            .transpose()?
            .flatten();
        let snapshot = versioning
            .map(|node| node.child("snapshot"))
            .transpose()?
            .flatten();
        let snapshot_versions = versioning
            .map(|node| node.child("snapshotVersions"))
            .transpose()?
            .flatten();
        if version.is_some() || snapshot.is_some() || snapshot_versions.is_some() {
            if let Some(node) = versioning {
                if node.child("latest")?.is_some()
                    || node.child("release")?.is_some()
                    || node.child("versions")?.is_some()
                {
                    return Err(xml::error(
                        "artifact version list/latest/release in snapshot metadata",
                    ));
                }
            }
            let snapshot = snapshot.map(parse_snapshot).transpose()?;
            let snapshot_versions = if let Some(node) = snapshot_versions {
                node.container()?;
                node.named("snapshotVersion")
                    .map(|node| {
                        Ok(SnapshotVersion {
                            extension: node.optional("extension")?,
                            classifier: node.optional("classifier")?,
                            value: node.optional("value")?,
                            updated: node.optional("updated")?,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                Vec::new()
            };
            Ok(Self::Snapshot(SnapshotMetadata {
                group_id,
                artifact_id,
                version,
                last_updated,
                snapshot,
                snapshot_versions,
            }))
        } else {
            let latest = versioning
                .map(|node| node.optional("latest"))
                .transpose()?
                .flatten();
            let release = versioning
                .map(|node| node.optional("release"))
                .transpose()?
                .flatten();
            let versions = match versioning
                .map(|node| node.child("versions"))
                .transpose()?
                .flatten()
            {
                Some(node) => {
                    node.container()?;
                    node.named("version")
                        .map(Node::value)
                        .collect::<Result<Vec<_>>>()?
                }
                None => Vec::new(),
            };
            Ok(Self::Artifact(ArtifactMetadata {
                group_id,
                artifact_id,
                latest,
                release,
                versions,
                last_updated,
            }))
        }
    }

    /// Returns the artifact's published version list, empty for version-level snapshot metadata.
    pub fn versions(&self) -> &[String] {
        match self {
            Self::Artifact(metadata) => &metadata.versions,
            Self::Snapshot(_) => &[],
        }
    }

    /// Returns only the repository's explicit latest field; it never guesses from version order.
    pub fn latest(&self) -> Option<&str> {
        match self {
            Self::Artifact(metadata) => metadata.latest.as_deref(),
            Self::Snapshot(_) => None,
        }
    }
}

fn parse_snapshot(node: &Node) -> Result<Snapshot> {
    let timestamp = node.optional("timestamp")?;
    let build_number = node
        .optional("buildNumber")?
        .map(|value| {
            if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(xml::error(
                    "snapshot buildNumber must be an unsigned integer",
                ));
            }
            value
                .parse()
                .map_err(|_| xml::error("snapshot buildNumber is out of range"))
        })
        .transpose()?;
    let local_copy = node
        .optional("localCopy")?
        .map(|value| match value.as_str() {
            "true" | "1" => Ok(true),
            "false" | "0" => Ok(false),
            _ => Err(xml::error("snapshot localCopy must be a boolean")),
        })
        .transpose()?;
    Ok(Snapshot {
        timestamp,
        build_number,
        local_copy,
    })
}
