use super::{
    MinecraftCompatibility, boolean_match, calendar_prerelease, forge, loader_release,
    minecraft_release,
};

/// Legacy 20.x/21.x omit Minecraft's initial 1; calendar versions include the
/// full Minecraft version plus a fourth NeoForge build number.
/// https://docs.neoforged.net/docs/gettingstarted/versioning#neoforge
pub(super) fn compatibility(version: &str, mc: &str) -> MinecraftCompatibility {
    let (loader, target_prerelease) = version
        .split_once('+')
        .map_or((version, None), |(loader, suffix)| (loader, Some(suffix)));
    if !loader_release(loader, 2) {
        return MinecraftCompatibility::Unknown;
    }
    let numeric = loader.split('-').next().unwrap();
    let mut components = numeric.split('.');
    let major = components.next().unwrap();
    let minor = components.next().unwrap();
    if major.len() == 2 && major >= "26" {
        return calendar_compatibility(numeric, target_prerelease, mc);
    }
    if target_prerelease.is_some() {
        return MinecraftCompatibility::Unknown;
    }
    if !matches!(major, "20" | "21") || (major == "20" && matches!(minor, "0" | "1")) {
        return MinecraftCompatibility::Unknown;
    }
    let mut minecraft = mc.split('.');
    let matches = minecraft.next() == Some("1")
        && minecraft.next() == Some(major)
        && if minor == "0" {
            minecraft.next().is_none()
        } else {
            minecraft.next() == Some(minor) && minecraft.next().is_none()
        };
    boolean_match(matches)
}

/// Legacy NeoForge encodes Minecraft 1.20.1 as either 1.20.1-47.x or bare 47.x.
pub(super) fn legacy_target(version: &str) -> Option<&str> {
    if version.starts_with("47.") {
        return loader_release(version, 2).then_some("1.20.1");
    }
    let loader = version.strip_prefix("1.20.1-")?;
    if loader.split('.').next() != Some("47") {
        return None;
    }
    forge::target(version)
}

fn calendar_compatibility(
    numeric: &str,
    target_prerelease: Option<&str>,
    mc: &str,
) -> MinecraftCompatibility {
    let (minecraft, _) = numeric.rsplit_once('.').unwrap();
    if minecraft.split('.').count() != 3
        || !minecraft_release(minecraft)
        || target_prerelease.is_some_and(|suffix| !calendar_prerelease(suffix))
    {
        return MinecraftCompatibility::Unknown;
    }
    let (requested, requested_prerelease) = mc
        .split_once('-')
        .map_or((mc, None), |(release, suffix)| (release, Some(suffix)));
    boolean_match(
        without_zero_patch(minecraft) == without_zero_patch(requested)
            && target_prerelease == requested_prerelease,
    )
}

fn without_zero_patch(version: &str) -> &str {
    match version.rsplit_once('.') {
        Some((base, "0")) if base.contains('.') => base,
        _ => version,
    }
}
