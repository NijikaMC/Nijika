use super::{loader_release, minecraft_release};

/// Forge encodes an exact Minecraft release before the first hyphen. Historic
/// releases may also repeat that same Minecraft version after the loader number.
pub(super) fn target(version: &str) -> Option<&str> {
    let (minecraft, loader) = version.split_once('-')?;
    if !minecraft_release(minecraft) {
        return None;
    }
    let loader = loader
        .strip_suffix(minecraft)
        .and_then(|prefix| prefix.strip_suffix('-'))
        .unwrap_or(loader);
    loader_release(loader, 2).then_some(minecraft)
}
