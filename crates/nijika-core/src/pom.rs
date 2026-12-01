//! Raw Maven POM models. Parsing does not interpolate properties, inherit parents, apply
//! dependency management, import BOMs, or resolve transitive dependencies.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Result,
    xml::{self, Node},
};

/// Original project fields; absent parent-inherited values remain absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MavenPom {
    pub model_version: Option<String>,
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    pub version: Option<String>,
    pub packaging: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub parent: Option<PomParent>,
    pub properties: BTreeMap<String, String>,
    pub dependencies: Vec<PomDependency>,
    pub dependency_management: Vec<PomDependency>,
    pub repositories: Vec<PomRepository>,
    pub licenses: Vec<PomLicense>,
    pub developers: Vec<PomDeveloper>,
    pub scm: Option<PomScm>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomParent {
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    pub version: Option<String>,
    /// None means omitted; Some("") preserves an explicitly disabled relative lookup.
    pub relative_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomDependency {
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    pub version: Option<String>,
    pub scope: Option<String>,
    /// Raw text, not a bool: `${optional.flag}` must survive parsing.
    pub optional: Option<String>,
    #[serde(rename = "type")]
    pub dependency_type: Option<String>,
    pub classifier: Option<String>,
    pub exclusions: Vec<PomExclusion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomExclusion {
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomRepository {
    pub id: Option<String>,
    pub name: Option<String>,
    pub url: Option<String>,
    pub layout: Option<String>,
    pub releases: Option<PomRepositoryPolicy>,
    pub snapshots: Option<PomRepositoryPolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomRepositoryPolicy {
    /// Raw text to preserve property expressions, just like dependency optional.
    pub enabled: Option<String>,
    pub update_policy: Option<String>,
    pub checksum_policy: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomLicense {
    pub name: Option<String>,
    pub url: Option<String>,
    pub distribution: Option<String>,
    pub comments: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomDeveloper {
    pub id: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub url: Option<String>,
    pub organization: Option<String>,
    pub organization_url: Option<String>,
    pub roles: Vec<String>,
    pub timezone: Option<String>,
    pub properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomScm {
    pub connection: Option<String>,
    pub developer_connection: Option<String>,
    pub tag: Option<String>,
    pub url: Option<String>,
}

impl MavenPom {
    /// Parses one complete Maven project document, allowing unknown fields and Maven namespaces.
    /// Values retain `${property}` expressions; no effective-model behavior is implied.
    pub fn parse(input: &str) -> Result<Self> {
        let root = xml::parse(input, "project", &["http://maven.apache.org/POM/4.0.0"])?;
        let parent = root
            .child("parent")?
            .map(|node| -> Result<PomParent> {
                Ok(PomParent {
                    group_id: node.optional("groupId")?,
                    artifact_id: node.optional("artifactId")?,
                    version: node.optional("version")?,
                    relative_path: node.optional("relativePath")?,
                })
            })
            .transpose()?;
        let dependency_management = root
            .child("dependencyManagement")?
            .map(|node| parse_dependencies(node, "dependencies"))
            .transpose()?
            .unwrap_or_default();
        let repositories = parse_list(&root, "repositories", "repository", parse_repository)?;
        let licenses = parse_list(&root, "licenses", "license", |node| {
            Ok(PomLicense {
                name: node.optional("name")?,
                url: node.optional("url")?,
                distribution: node.optional("distribution")?,
                comments: node.optional("comments")?,
            })
        })?;
        let developers = parse_list(&root, "developers", "developer", |node| {
            Ok(PomDeveloper {
                id: node.optional("id")?,
                name: node.optional("name")?,
                email: node.optional("email")?,
                url: node.optional("url")?,
                organization: node.optional("organization")?,
                organization_url: node.optional("organizationUrl")?,
                roles: parse_list(node, "roles", "role", Node::value)?,
                timezone: node.optional("timezone")?,
                properties: parse_properties(node)?,
            })
        })?;
        let scm = root
            .child("scm")?
            .map(|node| -> Result<PomScm> {
                Ok(PomScm {
                    connection: node.optional("connection")?,
                    developer_connection: node.optional("developerConnection")?,
                    tag: node.optional("tag")?,
                    url: node.optional("url")?,
                })
            })
            .transpose()?;
        Ok(Self {
            model_version: root.optional("modelVersion")?,
            group_id: root.optional("groupId")?,
            artifact_id: root.optional("artifactId")?,
            version: root.optional("version")?,
            packaging: root.optional("packaging")?,
            name: root.optional("name")?,
            description: root.optional("description")?,
            url: root.optional("url")?,
            parent,
            properties: parse_properties(&root)?,
            dependencies: parse_dependencies(&root, "dependencies")?,
            dependency_management,
            repositories,
            licenses,
            developers,
            scm,
        })
    }

    /// Returns only explicitly declared project dependencies, not management entries or inherited ones.
    pub fn direct_dependencies(&self) -> &[PomDependency] {
        &self.dependencies
    }
}

fn parse_properties(parent: &Node) -> Result<BTreeMap<String, String>> {
    let mut properties = BTreeMap::new();
    if let Some(node) = parent.child("properties")? {
        node.container()?;
        for property in node.maven_children() {
            if properties
                .insert(property.name.clone(), property.value()?)
                .is_some()
            {
                return Err(xml::error(format!("duplicate property {}", property.name)));
            }
        }
    }
    Ok(properties)
}

fn parse_list<T>(
    parent: &Node,
    wrapper: &str,
    item: &str,
    parse: impl Fn(&Node) -> Result<T>,
) -> Result<Vec<T>> {
    match parent.child(wrapper)? {
        Some(node) => {
            node.container()?;
            node.named(item).map(parse).collect()
        }
        None => Ok(Vec::new()),
    }
}

fn parse_dependencies(parent: &Node, wrapper: &str) -> Result<Vec<PomDependency>> {
    parse_list(parent, wrapper, "dependency", |node| {
        Ok(PomDependency {
            group_id: node.optional("groupId")?,
            artifact_id: node.optional("artifactId")?,
            version: node.optional("version")?,
            scope: node.optional("scope")?,
            optional: node.optional("optional")?,
            dependency_type: node.optional("type")?,
            classifier: node.optional("classifier")?,
            exclusions: parse_list(node, "exclusions", "exclusion", |node| {
                Ok(PomExclusion {
                    group_id: node.optional("groupId")?,
                    artifact_id: node.optional("artifactId")?,
                })
            })?,
        })
    })
}

fn parse_repository(node: &Node) -> Result<PomRepository> {
    fn policy(node: &Node) -> Result<PomRepositoryPolicy> {
        Ok(PomRepositoryPolicy {
            enabled: node.optional("enabled")?,
            update_policy: node.optional("updatePolicy")?,
            checksum_policy: node.optional("checksumPolicy")?,
        })
    }
    Ok(PomRepository {
        id: node.optional("id")?,
        name: node.optional("name")?,
        url: node.optional("url")?,
        layout: node.optional("layout")?,
        releases: node.child("releases")?.map(policy).transpose()?,
        snapshots: node.child("snapshots")?.map(policy).transpose()?,
    })
}
