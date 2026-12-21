//! Explicit Minecraft compatibility, with Skip for strategies that do not inspect targets.
mod fabric;
mod forge;
mod neoforge;

use std::borrow::Cow;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{NijikaError, Result};

/// Choose how to match an artifact version to a Minecraft version.
/// Strategies for encoded targets recognize known encodings; version ordering
/// alone provides no Minecraft compatibility data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MinecraftVersionStrategy {
    Forge,
    /// Recognizes 20.x/21.x and the four-component calendar scheme introduced
    /// in 26.1. Use LegacyNeoForge for Minecraft 1.20.1.
    NeoForge,
    /// Recognizes the Minecraft 1.20.1 NeoForge family as 1.20.1-47.x or bare 47.x.
    LegacyNeoForge,
    /// Shared Fabric/Quilt Loader identity; versions do not encode a Minecraft target.
    FabricLoader,
    FabricApi,
    Yarn,
    /// Recognizes Quilt Mappings' Minecraft target in the MC+build.N encoding.
    QuiltMappings,
    /// Skip Minecraft compatibility checks for Gradle plugins.
    GradlePlugin,
    /// Literal matching only; caller controls boundaries through `pattern`.
    Prefix,
    /// Literal matching only; caller controls boundaries through `pattern`.
    Suffix,
    /// Explicit caller-supplied regex, compiled once for bulk matching.
    Regex,
    /// Skip compatibility checks when no matching strategy is selected.
    #[default]
    None,
}

/// Unknown is not incompatible: no trustworthy encoded target was available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MinecraftCompatibility {
    Compatible,
    Incompatible,
    Unknown,
    /// The selected strategy does not perform Minecraft compatibility checks.
    Skip,
}

/// An input version and its compatibility, preserving the original version text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftVersionMatch {
    pub version: String,
    pub compatibility: MinecraftCompatibility,
}

/// Inspect a single version. Strategies for encoded targets require recognized
/// formats and otherwise return `Unknown` rather than guessing.
/// Fabric/Quilt Loader, GradlePlugin and None return Skip without inspecting the version or target.
///
/// Prefix/suffix use the literal `pattern`, or `mc` when absent. All custom
/// patterns support `{mc}` substitution. Regex requires a pattern and escapes
/// substituted Minecraft text; the rest is caller-supplied regex syntax.
/// Regex matching is unanchored unless the caller supplies `^` and `$`.
pub fn compatibility(
    version: &str,
    mc: &str,
    strategy: MinecraftVersionStrategy,
    pattern: Option<&str>,
) -> Result<MinecraftCompatibility> {
    Ok(Matcher::new(mc, strategy, pattern)?.check(version, mc))
}

/// Annotate every input version in order, preserving duplicates.
/// Fabric/Quilt Loader, GradlePlugin and None mark each version Skip without inspecting targets.
/// Other strategies validate/compile custom patterns once, even for empty input.
pub fn filter_minecraft_versions<'a>(
    versions: impl IntoIterator<Item = &'a String>,
    mc: &str,
    strategy: MinecraftVersionStrategy,
    pattern: Option<&str>,
) -> Result<Vec<MinecraftVersionMatch>> {
    let matcher = Matcher::new(mc, strategy, pattern)?;
    Ok(versions
        .into_iter()
        .map(|version| MinecraftVersionMatch {
            version: version.clone(),
            compatibility: matcher.check(version, mc),
        })
        .collect())
}

enum Matcher {
    Builtin(MinecraftVersionStrategy),
    Prefix(String),
    Suffix(String),
    Regex(Regex),
}

impl Matcher {
    fn new(mc: &str, strategy: MinecraftVersionStrategy, pattern: Option<&str>) -> Result<Self> {
        match strategy {
            MinecraftVersionStrategy::Prefix | MinecraftVersionStrategy::Suffix => {
                let literal = pattern.unwrap_or(mc).replace("{mc}", mc);
                if literal.is_empty() {
                    return Err(NijikaError::InvalidConfig {
                        message: "Minecraft match pattern must not be empty".into(),
                    });
                }
                Ok(if strategy == MinecraftVersionStrategy::Prefix {
                    Self::Prefix(literal)
                } else {
                    Self::Suffix(literal)
                })
            }
            MinecraftVersionStrategy::Regex => {
                let pattern = pattern.unwrap_or_default();
                let expression = if pattern.contains("{mc}") {
                    Cow::Owned(pattern.replace("{mc}", &regex::escape(mc)))
                } else {
                    Cow::Borrowed(pattern)
                };
                if expression.is_empty() {
                    return Err(NijikaError::InvalidConfig {
                        message: "regex strategy requires a nonempty pattern".into(),
                    });
                }
                Regex::new(&expression)
                    .map(Self::Regex)
                    .map_err(|_| NijikaError::InvalidConfig {
                        message: "invalid Minecraft compatibility regex".into(),
                    })
            }
            _ => Ok(Self::Builtin(strategy)),
        }
    }

    fn check(&self, version: &str, mc: &str) -> MinecraftCompatibility {
        match self {
            Self::Prefix(pattern) => boolean_match(version.starts_with(pattern)),
            Self::Suffix(pattern) => boolean_match(version.ends_with(pattern)),
            Self::Regex(pattern) => boolean_match(pattern.is_match(version)),
            Self::Builtin(
                MinecraftVersionStrategy::FabricLoader
                | MinecraftVersionStrategy::GradlePlugin
                | MinecraftVersionStrategy::None,
            ) => MinecraftCompatibility::Skip,
            Self::Builtin(strategy) => {
                if !minecraft_identifier(mc) {
                    return MinecraftCompatibility::Unknown;
                }
                let target = match strategy {
                    MinecraftVersionStrategy::Forge => forge::target(version),
                    MinecraftVersionStrategy::LegacyNeoForge => neoforge::legacy_target(version),
                    MinecraftVersionStrategy::NeoForge => {
                        return neoforge::compatibility(version, mc);
                    }
                    MinecraftVersionStrategy::FabricApi => fabric::api_target(version),
                    MinecraftVersionStrategy::Yarn => fabric::yarn_target(version),
                    MinecraftVersionStrategy::QuiltMappings => fabric::yarn_target(version),
                    _ => None,
                };
                target.map_or(MinecraftCompatibility::Unknown, |target| {
                    boolean_match(target == mc)
                })
            }
        }
    }
}

fn boolean_match(matches: bool) -> MinecraftCompatibility {
    if matches {
        MinecraftCompatibility::Compatible
    } else {
        MinecraftCompatibility::Incompatible
    }
}

fn decimal(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn canonical_decimal(value: &str) -> bool {
    decimal(value) && (value == "0" || !value.starts_with('0'))
}

fn numeric_release(value: &str, minimum_components: usize) -> bool {
    let mut count = 0;
    value.split('.').all(|part| {
        count += 1;
        canonical_decimal(part)
    }) && count >= minimum_components
}

fn minecraft_release(value: &str) -> bool {
    let mut components = value.split('.');
    let major = components.next().unwrap_or_default();
    let Some(release) = components.next() else {
        return false;
    };
    if !canonical_decimal(release)
        || components
            .next()
            .is_some_and(|patch| !canonical_decimal(patch))
        || components.next().is_some()
    {
        return false;
    }
    major == "1"
        || (major.len() == 2 && canonical_decimal(major) && major >= "26" && release != "0")
}

// Recognize legacy releases/pre/rc/weekly snapshots and calendar releases with
// explicit -snapshot-N, -pre-N or -rc-N suffixes. Other formats stay unknown.
fn minecraft_identifier(value: &str) -> bool {
    if minecraft_release(value) {
        return true;
    }
    if let Some((base, suffix)) = value.split_once('-') {
        return minecraft_release(base)
            && if base.starts_with("1.") {
                suffix
                    .strip_prefix("pre")
                    .or_else(|| suffix.strip_prefix("rc"))
                    .is_some_and(|number| canonical_decimal(number) && number != "0")
            } else {
                calendar_prerelease(suffix)
            };
    }
    let bytes = value.as_bytes();
    bytes.len() == 6
        && bytes[..2].iter().all(u8::is_ascii_digit)
        && bytes[2] == b'w'
        && bytes[3..5].iter().all(u8::is_ascii_digit)
        && bytes[3..5] >= b"01"[..]
        && bytes[3..5] <= b"53"[..]
        && bytes[5].is_ascii_lowercase()
}

fn calendar_prerelease(value: &str) -> bool {
    ["snapshot-", "pre-", "rc-"].iter().any(|prefix| {
        value
            .strip_prefix(*prefix)
            .is_some_and(|number| canonical_decimal(number) && number != "0")
    })
}

// Loader numeric versions with optional well-known prerelease qualifiers.
fn loader_release(value: &str, minimum_components: usize) -> bool {
    let (release, suffix) = value
        .split_once('-')
        .map_or((value, None), |(base, suffix)| (base, Some(suffix)));
    numeric_release(release, minimum_components)
        && suffix.is_none_or(|suffix| {
            ["alpha", "beta", "rc"].iter().any(|qualifier| {
                suffix.strip_prefix(*qualifier).is_some_and(|number| {
                    number.is_empty() || decimal(number.strip_prefix('.').unwrap_or(number))
                })
            })
        })
}
