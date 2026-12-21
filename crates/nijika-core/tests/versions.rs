use std::cmp::Ordering;

use nijika_core::NijikaError;
use nijika_core::minecraft::{
    MinecraftCompatibility::{Compatible, Incompatible, Skip, Unknown},
    MinecraftVersionStrategy as Strategy, compatibility, filter_minecraft_versions,
};
use nijika_core::version::{
    VersionFilter, compare_versions, filter_versions, is_stable, sort_by_version, sort_versions,
};

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn assert_ordered(values: &[&str]) {
    for (index, low) in values.iter().enumerate() {
        for high in &values[index + 1..] {
            assert_eq!(
                compare_versions(low, high),
                Ordering::Less,
                "{low} < {high}"
            );
            assert_eq!(
                compare_versions(high, low),
                Ordering::Greater,
                "{high} > {low}"
            );
        }
    }
}

#[test]
fn maven_qualifiers_and_nested_numeric_lists() {
    assert_ordered(&[
        "1-alpha2snapshot",
        "1-alpha2",
        "1-alpha-123",
        "1-beta-2",
        "1-beta123",
        "1-m2",
        "1-m11",
        "1-rc",
        "1-cr2",
        "1-rc123",
        "1-SNAPSHOT",
        "1",
        "1-sp",
        "1-sp2",
        "1-sp123",
        "1-abc",
        "1-def",
        "1-pom-1",
        "1-1-snapshot",
        "1-1",
        "1-2",
        "1-123",
    ]);
    assert_ordered(&[
        "2.0", "2.0.a", "2-1", "2.0.2", "2.0.123", "2.1.0", "2.1-a", "2.1b", "2.1-c", "2.1-1",
        "2.1.0.1", "2.2", "2.123", "11.a2", "11.a11", "11.b2", "11.b11", "11.m2", "11.m11", "11",
        "11.a", "11b", "11c", "11m",
    ]);
    assert_ordered(&["1-0.alpha", "1-0.beta", "1"]);
    assert_ordered(&[
        "1-0.alpha",
        "1-0.beta",
        "1-0.alpha.1",
        "1",
        "1.0-sp",
        "1.0-unknown",
        "1.0-1",
    ]);
    assert_ordered(&["6.1.0rc3", "6.1.0", "6.1H.5-beta"]);
}

#[test]
fn neutral_components_do_not_erase_maven_list_boundaries() {
    assert_ordered(&["0", "0-0-2", "0-1", "0-2", "0.1", "1", "2"]);
    assert_ordered(&["1", "1--2", "1-1", "1-2", "1.1"]);
    assert_ordered(&["1-alpha", "1-alpha1", "1-0.alpha", "1-0.alpha1", "1"]);

    let versions = strings(&["2", "0-2", "1", "0.0-2", "0-1", "0.1"]);
    let bounds = VersionFilter {
        minimum: Some("0-2".into()),
        maximum: Some("1".into()),
        ..Default::default()
    };
    assert_eq!(
        filter_versions(&versions, &bounds),
        strings(&["0-2", "1", "0.0-2", "0.1"])
    );
}

#[test]
fn aliases_zero_normalization_and_separator_equivalence() {
    for (a, b) in [
        ("1", "1.0.0"),
        ("1", "1-0"),
        ("1", "1.0-0"),
        ("1", "000000000000000000000000001"),
        ("0", "0000000000000000000000000"),
        ("1", "1GA"),
        ("1", "1-final"),
        ("1", "1.release"),
        ("1a1", "1-alpha-1"),
        ("1b2", "1-beta-2"),
        ("1m3", "1-milestone-3"),
        ("1cr2", "1RC2"),
        ("1x", "1.0.0-x"),
        ("1.0a", "1-a"),
        ("1-UNKNOWN", "1-unknown"),
        ("", "0"),
        ("1-0.0.alpha", "1-0.alpha"),
        ("1-0.alpha1", "1-0.a1"),
        ("1--2", "1-0-2"),
        ("0.0-2", "0-2"),
    ] {
        assert_eq!(compare_versions(a, b), Ordering::Equal, "{a} == {b}");
        assert_eq!(compare_versions(b, a), Ordering::Equal, "{b} == {a}");
    }
    // Short aliases apply only immediately before a digit, not to bare letters.
    assert_ordered(&["1-alpha", "1", "1-a"]);
    for qualifier in ["abc", "alpha", "a", "beta", "b", "milestone", "m", "RC"] {
        assert_eq!(
            compare_versions(
                &format!("1.0.0.{qualifier}1"),
                &format!("1.0.0-{qualifier}2")
            ),
            Ordering::Less
        );
        assert_eq!(
            compare_versions(&format!("2-{qualifier}"), &format!("2.0.0.{qualifier}")),
            Ordering::Equal
        );
    }
}

#[test]
fn numeric_components_are_unbounded_and_not_semver() {
    let huge = "9".repeat(2048);
    let larger = format!("1{}", "0".repeat(2048));
    assert_eq!(compare_versions(&huge, &larger), Ordering::Less);
    assert_eq!(
        compare_versions(&format!("000{huge}"), &huge),
        Ordering::Equal
    );
    assert_eq!(compare_versions("1.10", "1.9"), Ordering::Greater);
    assert_eq!(compare_versions("1.0-1", "1.0.1"), Ordering::Less);
    assert_eq!(compare_versions("1.0-unknown", "1.0"), Ordering::Greater);
}

#[test]
fn comparison_is_antisymmetric_and_transitive_even_for_unusual_formats() {
    let versions = [
        "",
        "0",
        "0-2",
        "0.0-2",
        "0.1",
        "0-0-2",
        "2",
        "1",
        "1.0",
        "1-final",
        "1-0.alpha",
        "1-0.beta",
        "1-0.alpha.1",
        "1-0.final.1",
        "1-0.sp.1",
        "1-alpha",
        "1-0.0.alpha",
        "1-0.alpha1",
        "1.0-alpha2",
        "1.0-alpha-1",
        "1.0-sp",
        "1.0-unknown",
        "1.0-1",
        "1.0.1",
        "1.0.0.X1",
        "1.0.0-X2",
        "6.1.0rc3",
        "6.1.0",
        "6.1H.5-beta",
        "1+build.1",
        "1--2",
        "1..2",
        "1-β",
        "1-sβ",
        "99999999999999999999999999",
    ];
    for a in versions {
        for b in versions {
            let ab = compare_versions(a, b);
            assert_eq!(ab, compare_versions(b, a).reverse(), "{a}, {b}");
            for c in versions {
                if ab != Ordering::Greater && compare_versions(b, c) != Ordering::Greater {
                    assert_ne!(
                        compare_versions(a, c),
                        Ordering::Greater,
                        "{a} <= {b} <= {c}"
                    );
                }
            }
        }
    }
}

#[test]
fn sorting_preserves_spellings_and_has_lexical_ties() {
    let mut versions = strings(&["2", "1.0", "1-final", "1", "1-alpha", "1.0.0", "1"]);
    sort_versions(&mut versions);
    assert_eq!(
        versions,
        strings(&["1-alpha", "1", "1", "1-final", "1.0", "1.0.0", "2"])
    );
    // Records need neither Clone nor Ord. Exercise a non-self-inverse 3-cycle.
    struct Record {
        version: String,
        id: usize,
    }
    let mut records = [
        Record {
            version: "2".into(),
            id: 0,
        },
        Record {
            version: "3".into(),
            id: 1,
        },
        Record {
            version: "1".into(),
            id: 2,
        },
    ];
    sort_by_version(&mut records, |record| &record.version);
    assert_eq!(records.map(|record| record.id), [2, 0, 1]);
    let mut duplicates = [
        Record {
            version: "1".into(),
            id: 0,
        },
        Record {
            version: "1".into(),
            id: 1,
        },
    ];
    sort_by_version(&mut duplicates, |record| &record.version);
    assert_eq!(duplicates.map(|record| record.id), [0, 1]);
    sort_versions(&mut []);
}

#[test]
fn stable_detection_is_conservative_and_unicode_safe() {
    for version in [
        "1",
        "1.2.3",
        "001.002",
        "1.0-final",
        "1.0GA",
        "1.release",
        "1-sp",
        "1-SP12",
        "1.0-sp.1",
    ] {
        assert!(is_stable(version), "{version}");
    }
    for version in [
        "",
        "latest",
        "v1.2",
        ".1",
        "1.",
        "1..2",
        "1-",
        "1--final",
        "1..final",
        "1-alpha",
        "1-a1",
        "1-beta",
        "1-m1",
        "1-cr1",
        "1-SNAPSHOT",
        "1-unknown",
        "1+build.2",
        "1-final1",
        "1-spx",
        "1-sp-",
        "1-β",
        "1-sβ",
        "١.٢",
    ] {
        assert!(!is_stable(version), "{version}");
    }
}

#[test]
fn version_filters_have_inclusive_maven_bounds_and_keep_input_order() {
    let versions = strings(&["2", "1.0", "1-alpha", "1-final", "1.1", "1-custom", "1.0.0"]);
    let filter = VersionFilter {
        minimum: Some("1".into()),
        maximum: Some("1.0".into()),
        ..Default::default()
    };
    assert_eq!(
        filter_versions(&versions, &filter),
        strings(&["1.0", "1-final", "1.0.0"])
    );
    let filter = VersionFilter {
        stable_only: true,
        prefix: Some("1".into()),
        minimum: Some("1".into()),
        maximum: Some("1.1".into()),
    };
    assert_eq!(
        filter_versions(&versions, &filter),
        strings(&["1.0", "1-final", "1.1", "1.0.0"])
    );
    let filter = VersionFilter {
        minimum: Some("2".into()),
        maximum: Some("1".into()),
        ..Default::default()
    };
    assert!(filter_versions(&versions, &filter).is_empty());
    assert_eq!(
        filter_versions(&versions, &VersionFilter::default()),
        versions
    );
}

#[test]
fn forge_uses_exact_minecraft_boundaries_and_rejects_uncertain_formats() {
    for (version, mc, expected) in [
        ("1.20.1-47.2.0", "1.20.1", Compatible),
        ("1.20.1-47.2.0", "1.20", Incompatible),
        ("1.20.10-47.2.0", "1.20.1", Incompatible),
        ("1.7.10-10.13.4.1614-1.7.10", "1.7.10", Compatible),
        ("1.20.1-47.2.0", "1.20.1garbage", Unknown),
        ("1.20.1-unknown", "1.20.1", Unknown),
        ("1.20.1-", "1.20.1", Unknown),
        ("47.2.0", "1.20.1", Unknown),
        ("1.20.1garbage-47.2.0", "1.20.1", Unknown),
        ("1.20.1-47.2.0-garbage", "1.20.1", Unknown),
    ] {
        assert_eq!(
            compatibility(version, mc, Strategy::Forge, None).unwrap(),
            expected,
            "{version}, {mc}"
        );
    }
}

#[test]
fn neoforge_only_recognizes_modern_schemes() {
    for (version, mc, expected) in [
        ("20.2", "1.20.2", Compatible),
        ("20.2.86", "1.20.2", Compatible),
        ("20.2.86-beta", "1.20.2", Compatible),
        ("20.2.86", "1.20.1", Incompatible),
        ("20.4.237", "1.20.4", Compatible),
        ("21.0.1", "1.21", Compatible),
        ("21.0.1", "1.21.1", Incompatible),
        ("21.1", "1.21.1", Compatible),
        ("21.1.72", "1.21.1", Compatible),
        ("21.10.1", "1.21.1", Incompatible),
        ("1.20.1-47.1.79", "1.20.1", Unknown),
        ("1.20.1-47.1.79", "1.20.2", Unknown),
        ("47.1.82", "1.20.1", Unknown),
        ("1.20.1-48.1.0", "1.20.1", Unknown),
        ("1.20.2-48.1.0", "1.20.2", Unknown),
        ("20.1.1", "1.20.1", Unknown),
        ("19.4.1", "1.19.4", Unknown),
        ("22.1.1", "1.22.1", Unknown),
        ("21", "1.21", Unknown),
        ("21.01.1", "1.21.1", Unknown),
        ("21.x.1", "1.21.1", Unknown),
        ("21.1.1-unknown", "1.21.1", Unknown),
    ] {
        assert_eq!(
            compatibility(version, mc, Strategy::NeoForge, None).unwrap(),
            expected,
            "{version}, {mc}"
        );
    }
}

#[test]
fn legacy_neoforge_only_recognizes_the_minecraft_1_20_1_family() {
    for (version, mc, expected) in [
        ("1.20.1-47.1.79", "1.20.1", Compatible),
        ("1.20.1-47.1.79", "1.20.2", Incompatible),
        ("1.20.1-47.1.79", "26.1", Incompatible),
        ("1.20.1-47.1.79", "1.20.1garbage", Unknown),
        ("1.20.1-47.1.79garbage", "1.20.1", Unknown),
        ("1.20.1-48.1.0", "1.20.1", Unknown),
        ("1.20.10-47.1.79", "1.20.1", Unknown),
        ("1.20.2-48.1.0", "1.20.2", Unknown),
        ("47.1.82", "1.20.1", Compatible),
        ("47.1.82", "1.20.2", Incompatible),
        ("47.1.82-beta", "1.20.1", Compatible),
        ("48.1.0", "1.20.1", Unknown),
        ("047.1.82", "1.20.1", Unknown),
        ("47.01.82", "1.20.1", Unknown),
        ("47..82", "1.20.1", Unknown),
        ("47.1.82-custom", "1.20.1", Unknown),
        ("47.1.82+custom", "1.20.1", Unknown),
        ("20.1.1", "1.20.1", Unknown),
        ("20.2.86", "1.20.1", Unknown),
        ("21.1.72", "1.21.1", Unknown),
        ("26.1.2.79", "26.1.2", Unknown),
        ("custom", "1.20.1", Unknown),
    ] {
        assert_eq!(
            compatibility(version, mc, Strategy::LegacyNeoForge, None).unwrap(),
            expected,
            "{version}, {mc}"
        );
    }
}

#[test]
fn neoforge_calendar_versions_preserve_hotfix_and_prerelease_boundaries() {
    // Published samples: https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml
    for (version, mc, expected) in [
        ("26.1.0.10-beta", "26.1", Compatible),
        ("26.1.0.10-beta", "26.1.0", Compatible),
        ("26.1.0.10-beta", "26.1.1", Incompatible),
        ("26.1.0.10-beta", "1.26.1", Incompatible),
        ("26.1.2.79", "26.1.2", Compatible),
        ("26.1.2.79", "26.1", Incompatible),
        ("26.1.2.79", "26.1.1", Incompatible),
        ("26.2.0.0-beta", "26.2", Compatible),
        ("26.3.0.102", "26.3", Compatible),
        ("26.3.0.102", "26.30", Incompatible),
        ("27.1.0.1", "27.1", Compatible),
        ("26.1.0.0-alpha.1+snapshot-1", "26.1-snapshot-1", Compatible),
        ("26.1.0.0-alpha.1+snapshot-1", "26.1", Incompatible),
        (
            "26.1.0.0-alpha.1+snapshot-1",
            "26.1-snapshot-2",
            Incompatible,
        ),
        ("26.1.0.0-alpha.15+pre-3", "26.1-pre-3", Compatible),
        ("26.1.0.0-alpha.15+pre-3", "26.1-rc-3", Incompatible),
        ("26.1.0.10-beta", "26.1-pre-3", Incompatible),
        ("26.1.0.10-beta", "26.1-snapshot-0", Unknown),
        ("26.1.0.10-beta", "26.1-pre3", Unknown),
        ("26.1.0.10-beta", "26.01", Unknown),
        ("26.1.0.10-beta", "26.0", Unknown),
        ("26.1.0.0-alpha.1+snapshot-0", "26.1", Unknown),
        ("26.1.0.0-alpha.1+custom", "26.1", Unknown),
        ("26.1.0.10-unknown", "26.1", Unknown),
        ("26.1.0", "26.1", Unknown),
        ("26.1", "26.1", Unknown),
        ("26.1.0.10.1", "26.1", Unknown),
        ("26.01.0.10", "26.1", Unknown),
        ("26.1.00.10", "26.1", Unknown),
        ("26.0.0.1", "26.1", Unknown),
        ("25.1.0.1", "26.1", Unknown),
        ("21.1.72", "26.1", Incompatible),
        ("21.1.72+snapshot-1", "1.21.1", Unknown),
    ] {
        assert_eq!(
            compatibility(version, mc, Strategy::NeoForge, None).unwrap(),
            expected,
            "{version}, {mc}"
        );
    }
}

#[test]
fn fabric_and_quilt_strategies_respect_project_specific_encodings() {
    for (version, mc, strategy, expected) in [
        ("0.92.2+1.20.1", "1.20.1", Strategy::FabricApi, Compatible),
        (
            "0.92.2+1.20.10",
            "1.20.1",
            Strategy::FabricApi,
            Incompatible,
        ),
        (
            "0.92.2+1.20.1-extra",
            "1.20.1",
            Strategy::FabricApi,
            Unknown,
        ),
        ("0.92.2", "1.20.1", Strategy::FabricApi, Unknown),
        ("garbage+1.20.1", "1.20.1", Strategy::FabricApi, Unknown),
        ("1.20.1+build.10", "1.20.1", Strategy::Yarn, Compatible),
        ("1.20.1+build.10", "1.20", Strategy::Yarn, Incompatible),
        (
            "1.21.2-pre1+build.2",
            "1.21.2-pre1",
            Strategy::Yarn,
            Compatible,
        ),
        ("24w14a+build.1", "24w14a", Strategy::Yarn, Compatible),
        ("26.1+build.1", "26.1", Strategy::Yarn, Compatible),
        (
            "26.1-snapshot-1+build.2",
            "26.1-snapshot-1",
            Strategy::Yarn,
            Compatible,
        ),
        (
            "26.1-pre-3+build.2",
            "26.1-pre-3",
            Strategy::Yarn,
            Compatible,
        ),
        ("26.1-rc-1+build.2", "26.1-rc-1", Strategy::Yarn, Compatible),
        ("26.1-snapshot-0+build.1", "26.1", Strategy::Yarn, Unknown),
        ("26.01+build.1", "26.1", Strategy::Yarn, Unknown),
        ("24w54a+build.1", "24w54a", Strategy::Yarn, Unknown),
        ("1.20.1+build.1-extra", "1.20.1", Strategy::Yarn, Unknown),
        ("1.20.1+build.x", "1.20.1", Strategy::Yarn, Unknown),
        ("1.20.1+build.", "1.20.1", Strategy::Yarn, Unknown),
        ("1.20.1+quilt.1", "1.20.1", Strategy::QuiltMappings, Unknown),
        ("0.15.7", "1.20.1", Strategy::FabricLoader, Skip),
        ("0.92.2+1.20.1", "1.20.1", Strategy::FabricLoader, Skip),
        ("1.20.1-47.1.79", "1.20.1", Strategy::FabricLoader, Skip),
        (
            "1.20.1+build.10",
            "1.20.1",
            Strategy::QuiltMappings,
            Compatible,
        ),
        (
            "1.20.1+build.10",
            "1.20.2",
            Strategy::QuiltMappings,
            Incompatible,
        ),
        (
            "1.21.11-pre1+build.1",
            "1.21.11-pre1",
            Strategy::QuiltMappings,
            Compatible,
        ),
        (
            "25w46a+build.1",
            "25w46a",
            Strategy::QuiltMappings,
            Compatible,
        ),
        ("1.20.1+build.x", "1.20.1", Strategy::QuiltMappings, Unknown),
        ("custom", "1.20.1", Strategy::None, Skip),
    ] {
        assert_eq!(
            compatibility(version, mc, strategy, None).unwrap(),
            expected,
            "{version}, {mc}"
        );
    }
}

#[test]
fn explicit_matchers_support_literals_and_regex_with_escaped_mc() {
    assert_eq!(
        compatibility("mc1.20.1-2", "1.20.1", Strategy::Prefix, Some("mc{mc}-")).unwrap(),
        Compatible
    );
    assert_eq!(
        compatibility("1.20.10-2", "1.20.1", Strategy::Prefix, Some("{mc}-")).unwrap(),
        Incompatible
    );
    assert_eq!(
        compatibility("2+1.20.1", "1.20.1", Strategy::Suffix, Some("+{mc}")).unwrap(),
        Compatible
    );
    assert_eq!(
        compatibility("2+1.20.1", "1.20.1", Strategy::Suffix, None).unwrap(),
        Compatible
    );
    assert_eq!(
        compatibility("1.20.1-2", "1.20.1", Strategy::Prefix, None).unwrap(),
        Compatible
    );
    let pattern = Some(r"^{mc}-[0-9]+$");
    assert_eq!(
        compatibility("1.20.1-2", "1.20.1", Strategy::Regex, pattern).unwrap(),
        Compatible
    );
    assert_eq!(
        compatibility("1x20x1-2", "1.20.1", Strategy::Regex, pattern).unwrap(),
        Incompatible
    );
    assert_eq!(
        compatibility("1.20.1-2-extra", "1.20.1", Strategy::Regex, pattern).unwrap(),
        Incompatible
    );
}

#[test]
fn regex_requires_a_nonempty_expression_after_substitution() {
    for pattern in ["{mc}", "{mc}{mc}"] {
        assert!(matches!(
            compatibility("1.20.1", "", Strategy::Regex, Some(pattern)),
            Err(NijikaError::InvalidConfig { .. })
        ));
        assert!(matches!(
            filter_minecraft_versions(&[], "", Strategy::Regex, Some(pattern)),
            Err(NijikaError::InvalidConfig { .. })
        ));
    }
    assert_eq!(
        compatibility("1.20.1", "", Strategy::Regex, Some(r"^1\.20\.")).unwrap(),
        Compatible
    );
    assert_eq!(
        compatibility("1.20.1", "", Strategy::Regex, Some("^{mc}$")).unwrap(),
        Incompatible
    );
}

#[test]
fn bulk_compatibility_marks_loader_plugins_and_none_as_skip_without_losing_inputs() {
    let versions = strings(&["0.16.0", "1.21.1+build.1", "0.16.0"]);
    for strategy in [
        Strategy::FabricLoader,
        Strategy::GradlePlugin,
        Strategy::None,
    ] {
        let matches = filter_minecraft_versions(&versions, "", strategy, Some("[")).unwrap();
        assert_eq!(
            matches.iter().map(|item| &item.version).collect::<Vec<_>>(),
            versions.iter().collect::<Vec<_>>()
        );
        assert_eq!(
            matches
                .iter()
                .map(|item| item.compatibility)
                .collect::<Vec<_>>(),
            [Skip, Skip, Skip]
        );
        assert_eq!(
            compatibility("custom", "", strategy, Some("[")).unwrap(),
            Skip
        );
        assert!(
            filter_minecraft_versions(&[], "", strategy, Some("["))
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn bulk_compatibility_preserves_every_input_and_validates_patterns_up_front() {
    let versions = strings(&[
        "1.20.1-47.1.0",
        "1.20.2-48.1.0",
        "malformed",
        "1.20.1-47.1.0",
    ]);
    let matches = filter_minecraft_versions(&versions, "1.20.1", Strategy::Forge, None).unwrap();
    assert_eq!(
        matches
            .iter()
            .map(|item| item.version.clone())
            .collect::<Vec<_>>(),
        versions
    );
    assert_eq!(
        matches
            .iter()
            .map(|item| item.compatibility)
            .collect::<Vec<_>>(),
        [Compatible, Incompatible, Unknown, Compatible]
    );
    for pattern in [None, Some(""), Some("[")] {
        assert!(filter_minecraft_versions(&[], "1.20.1", Strategy::Regex, pattern).is_err());
    }
    assert!(filter_minecraft_versions(&[], "", Strategy::Prefix, None).is_err());
    assert!(filter_minecraft_versions(&[], "1.20.1", Strategy::Suffix, Some("")).is_err());
    assert!(
        filter_minecraft_versions(&[], "1.20.1", Strategy::Regex, Some("^{mc}$"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn public_version_models_round_trip_camelcase_json() {
    let filter: VersionFilter =
        serde_json::from_str(r#"{"stableOnly":true,"minimum":"1"}"#).unwrap();
    assert!(filter.stable_only);
    assert_eq!(filter.maximum, None);
    assert_eq!(serde_json::to_value(filter).unwrap()["stableOnly"], true);
    assert_eq!(
        serde_json::to_value(Strategy::NeoForge).unwrap(),
        "neoforge"
    );
    assert_eq!(
        serde_json::to_value(Strategy::FabricApi).unwrap(),
        "fabricapi"
    );
    let matches = filter_minecraft_versions(
        &strings(&["1.20.1+build.1"]),
        "1.20.1",
        Strategy::Yarn,
        None,
    )
    .unwrap();
    let json = serde_json::to_string(&matches).unwrap();
    assert!(json.contains(r#""compatibility":"compatible""#));
    let decoded: Vec<nijika_core::minecraft::MinecraftVersionMatch> =
        serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, matches);
}
