use super::{canonical_decimal, loader_release, minecraft_identifier};

/// Fabric API has an explicit `+<minecraft>` suffix, unlike Fabric Loader/Loom.
pub(super) fn api_target(version: &str) -> Option<&str> {
    let (api, minecraft) = version.split_once('+')?;
    (loader_release(api, 2) && minecraft_identifier(minecraft)).then_some(minecraft)
}

/// Yarn and Quilt Mappings use `<minecraft>+build.<decimal>`.
/// Unrecognized Minecraft identifiers or build numbers remain unknown.
pub(super) fn yarn_target(version: &str) -> Option<&str> {
    let (minecraft, build) = version.split_once("+build.")?;
    (minecraft_identifier(minecraft) && canonical_decimal(build)).then_some(minecraft)
}
