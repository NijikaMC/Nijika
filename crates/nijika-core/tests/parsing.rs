use nijika_core::{MavenCoordinate, MavenMetadata, MavenPom, NijikaError};

const ARTIFACT: &str = include_str!("fixtures/artifact-metadata.xml");
const SNAPSHOT: &str = include_str!("fixtures/snapshot-metadata.xml");
const POM: &str = include_str!("fixtures/raw-project.pom.xml");

#[test]
fn coordinate_round_trip_and_exact_repository_paths() {
    let coordinate: MavenCoordinate = "net.neoforged:neoforge".parse().unwrap();
    assert_eq!(coordinate.to_string(), "net.neoforged:neoforge");
    assert_eq!(
        coordinate.metadata_path().unwrap(),
        "net/neoforged/neoforge/maven-metadata.xml"
    );
    assert!(coordinate.pom_path().is_err());
    let coordinate: MavenCoordinate = "org.example:demo-core:1.2-SNAPSHOT+build.4"
        .parse()
        .unwrap();
    assert_eq!(
        coordinate.metadata_path().unwrap(),
        "org/example/demo-core/1.2-SNAPSHOT+build.4/maven-metadata.xml"
    );
    assert_eq!(
        coordinate.pom_path().unwrap(),
        "org/example/demo-core/1.2-SNAPSHOT+build.4/demo-core-1.2-SNAPSHOT+build.4.pom"
    );
    let json = serde_json::to_value(&coordinate).unwrap();
    assert_eq!(json["groupId"], "org.example");
    assert_eq!(
        serde_json::from_value::<MavenCoordinate>(json).unwrap(),
        coordinate
    );
}

#[test]
fn coordinates_reject_invalid_syntax_and_path_escape_characters() {
    for value in [
        "",
        "g",
        "g:a:",
        ":a",
        "g:",
        "g:a:v:extra",
        ".g:a",
        "g..id:a",
        "g.:a",
        "../g:a",
        "g:..",
        "g:.",
        "g:a:..",
        "g:a:.",
        "g:a/b",
        "g:a\\b",
        "g:a:%2e%2e",
        "g:a:v?x",
        "g:a:v#x",
        "g:a:v x",
        "g:a:v\n",
        "g:a:v\0",
        "g:a:${revision}",
        "g:a:[1,2)",
        "组:a",
        "g:a:版本",
        "g:a:\u{7f}",
        "g:a:\u{1f}",
        "g:a:\u{202e}",
    ] {
        assert!(
            matches!(
                value.parse::<MavenCoordinate>(),
                Err(NijikaError::InvalidCoordinate { .. })
            ),
            "{value:?}"
        );
    }
}

#[test]
fn every_path_call_revalidates_public_and_deserialized_fields() {
    for (field, malicious) in [
        ("groupId", "../outside"),
        ("artifactId", "../outside"),
        ("version", "../outside"),
    ] {
        let mut json =
            serde_json::json!({"groupId":"org.example","artifactId":"demo","version":"1.0"});
        json[field] = malicious.into();
        let coordinate: MavenCoordinate = serde_json::from_value(json).unwrap();
        assert!(coordinate.validate().is_err());
        assert!(coordinate.metadata_path().is_err());
        assert!(coordinate.pom_path().is_err());
    }
    let mut coordinate = MavenCoordinate::new("org.example", "demo", Some("1.0".into())).unwrap();
    coordinate.version = Some("bad\\version".into());
    assert!(coordinate.metadata_path().is_err());
    assert!(coordinate.pom_path().is_err());
}

#[test]
fn artifact_metadata_preserves_explicit_fields_and_document_order() {
    let metadata = MavenMetadata::parse(ARTIFACT).unwrap();
    assert_eq!(metadata.versions(), ["21.1.0", "21.1.1", "21.1.2-beta"]);
    assert_eq!(metadata.latest(), Some("21.1.2-beta"));
    let MavenMetadata::Artifact(artifact) = &metadata else {
        panic!("artifact metadata expected")
    };
    assert_eq!(artifact.group_id.as_deref(), Some("net.neoforged"));
    assert_eq!(artifact.artifact_id.as_deref(), Some("neoforge"));
    assert_eq!(artifact.release.as_deref(), Some("21.1.1"));
    assert_eq!(artifact.last_updated.as_deref(), Some("20261109123456"));
    let json = serde_json::to_value(&metadata).unwrap();
    assert_eq!(json["kind"], "artifact");
    assert_eq!(json["groupId"], "net.neoforged");
    assert!(json.get("versioning").is_none());
    assert_eq!(
        serde_json::from_value::<MavenMetadata>(json).unwrap(),
        metadata
    );
}

#[test]
fn metadata_missing_fields_do_not_invent_latest_or_release() {
    for xml in [
        "<metadata/>",
        "<metadata><versioning/></metadata>",
        "<metadata><versioning><versions><version>9</version></versions></versioning></metadata>",
    ] {
        let metadata = MavenMetadata::parse(xml).unwrap();
        assert_eq!(metadata.latest(), None);
        let MavenMetadata::Artifact(artifact) = metadata else {
            panic!("artifact metadata expected")
        };
        assert_eq!(artifact.release, None);
        assert_eq!(artifact.last_updated, None);
    }
}

#[test]
fn snapshot_metadata_is_distinct_and_complete() {
    let metadata = MavenMetadata::parse(SNAPSHOT).unwrap();
    assert!(metadata.versions().is_empty());
    assert_eq!(metadata.latest(), None);
    let MavenMetadata::Snapshot(snapshot) = &metadata else {
        panic!("snapshot metadata expected")
    };
    assert_eq!(snapshot.group_id.as_deref(), Some("org.example"));
    assert_eq!(snapshot.artifact_id.as_deref(), Some("demo"));
    assert_eq!(snapshot.version.as_deref(), Some("1.2-SNAPSHOT"));
    assert_eq!(snapshot.last_updated.as_deref(), Some("20261109123456"));
    let detail = snapshot.snapshot.as_ref().unwrap();
    assert_eq!(detail.timestamp.as_deref(), Some("20261109.123456"));
    assert_eq!(detail.build_number, Some(42));
    assert_eq!(detail.local_copy, Some(false));
    assert_eq!(snapshot.snapshot_versions.len(), 2);
    assert_eq!(
        snapshot.snapshot_versions[0].extension.as_deref(),
        Some("pom")
    );
    assert_eq!(snapshot.snapshot_versions[0].classifier, None);
    assert_eq!(
        snapshot.snapshot_versions[0].value.as_deref(),
        Some("1.2-20261109.123456-42")
    );
    assert_eq!(
        snapshot.snapshot_versions[1].classifier.as_deref(),
        Some("sources")
    );
    assert_eq!(
        snapshot.snapshot_versions[1].updated.as_deref(),
        Some("20261109123456")
    );
    let json = serde_json::to_value(&metadata).unwrap();
    assert_eq!(json["kind"], "snapshot");
    assert_eq!(json["snapshot"]["buildNumber"], 42);
    assert_eq!(
        serde_json::from_value::<MavenMetadata>(json).unwrap(),
        metadata
    );
}

#[test]
fn local_snapshot_missing_optional_fields_and_numeric_boundaries() {
    let metadata = MavenMetadata::parse("<metadata><versioning><snapshot><localCopy>1</localCopy><buildNumber>18446744073709551615</buildNumber></snapshot></versioning></metadata>").unwrap();
    let MavenMetadata::Snapshot(metadata) = metadata else {
        panic!("snapshot metadata expected")
    };
    assert_eq!(metadata.version, None);
    assert!(metadata.snapshot_versions.is_empty());
    let snapshot = metadata.snapshot.unwrap();
    assert_eq!(snapshot.timestamp, None);
    assert_eq!(snapshot.local_copy, Some(true));
    assert_eq!(snapshot.build_number, Some(u64::MAX));
    for fragment in [
        "<buildNumber>-1</buildNumber>",
        "<buildNumber>+1</buildNumber>",
        "<buildNumber>18446744073709551616</buildNumber>",
        "<buildNumber/>",
        "<localCopy>yes</localCopy>",
        "<localCopy/>",
    ] {
        assert!(
            MavenMetadata::parse(&format!(
                "<metadata><versioning><snapshot>{fragment}</snapshot></versioning></metadata>"
            ))
            .is_err(),
            "{fragment}"
        );
    }
    for xml in [
        "<metadata><version>1-SNAPSHOT</version></metadata>",
        "<metadata><versioning><snapshotVersions/></versioning></metadata>",
        "<metadata><versioning><snapshot/></versioning></metadata>",
    ] {
        assert!(matches!(
            MavenMetadata::parse(xml).unwrap(),
            MavenMetadata::Snapshot(_)
        ));
    }
}

#[test]
fn raw_pom_captures_nested_fields_without_effective_model_resolution() {
    let pom = MavenPom::parse(POM).unwrap();
    assert_eq!(pom.model_version.as_deref(), Some("4.0.0"));
    assert_eq!(pom.group_id, None);
    assert_eq!(pom.artifact_id.as_deref(), Some("child"));
    assert_eq!(pom.version.as_deref(), Some("${revision}"));
    assert_eq!(pom.packaging.as_deref(), Some("jar"));
    assert_eq!(pom.name.as_deref(), Some("Raw & Honest"));
    assert_eq!(
        pom.description.as_deref(),
        Some("No ${property} expansion <here>")
    );
    assert_eq!(
        pom.url.as_deref(),
        Some("https://example.org/${artifactId}")
    );
    let parent = pom.parent.as_ref().unwrap();
    assert_eq!(parent.group_id.as_deref(), Some("org.parent"));
    assert_eq!(parent.artifact_id.as_deref(), Some("parent"));
    assert_eq!(parent.version.as_deref(), Some("${parent.version}"));
    assert_eq!(parent.relative_path.as_deref(), Some(""));
    assert_eq!(pom.properties["java.version"], "21");
    assert_eq!(pom.properties["custom_name"], "${revision}");
    assert_eq!(pom.properties["属性"], "原始");
    assert_eq!(pom.properties.keys().next().unwrap(), "custom_name");
    let dependencies = pom.direct_dependencies();
    assert_eq!(dependencies.len(), 1);
    let dependency = &dependencies[0];
    assert_eq!(dependency.group_id.as_deref(), Some("org.example"));
    assert_eq!(dependency.artifact_id.as_deref(), Some("library"));
    assert_eq!(dependency.version.as_deref(), Some("${library.version}"));
    assert_eq!(dependency.scope.as_deref(), Some("runtime"));
    assert_eq!(dependency.optional.as_deref(), Some("${feature.enabled}"));
    assert_eq!(dependency.dependency_type.as_deref(), Some("test-jar"));
    assert_eq!(dependency.classifier.as_deref(), Some("tests"));
    assert_eq!(
        dependency.exclusions[0].group_id.as_deref(),
        Some("bad.group")
    );
    assert_eq!(dependency.exclusions[0].artifact_id.as_deref(), Some("*"));
    assert_eq!(pom.dependency_management.len(), 1);
    assert_eq!(
        pom.dependency_management[0].scope.as_deref(),
        Some("import")
    );
    assert_eq!(
        pom.dependency_management[0].dependency_type.as_deref(),
        Some("pom")
    );
    assert_eq!(
        pom.dependency_management[0].version.as_deref(),
        Some("${bom.version}")
    );
    let repository = &pom.repositories[0];
    assert_eq!(repository.id.as_deref(), Some("custom"));
    assert_eq!(repository.name.as_deref(), Some("Custom Repository"));
    assert_eq!(repository.url.as_deref(), Some("https://example.org/maven"));
    assert_eq!(repository.layout.as_deref(), Some("default"));
    let releases = repository.releases.as_ref().unwrap();
    assert_eq!(releases.enabled.as_deref(), Some("true"));
    assert_eq!(releases.update_policy.as_deref(), Some("daily"));
    assert_eq!(releases.checksum_policy.as_deref(), Some("fail"));
    assert_eq!(
        repository.snapshots.as_ref().unwrap().enabled.as_deref(),
        Some("${snapshots.enabled}")
    );
    let license = &pom.licenses[0];
    assert_eq!(license.name.as_deref(), Some("MIT"));
    assert_eq!(
        license.url.as_deref(),
        Some("https://opensource.org/license/mit")
    );
    assert_eq!(license.distribution.as_deref(), Some("repo"));
    assert_eq!(license.comments.as_deref(), Some("Copyright retained"));
    let developer = &pom.developers[0];
    assert_eq!(developer.id.as_deref(), Some("dev"));
    assert_eq!(developer.name.as_deref(), Some("A Developer"));
    assert_eq!(developer.email.as_deref(), Some("dev@example.org"));
    assert_eq!(developer.url.as_deref(), Some("https://example.org/dev"));
    assert_eq!(developer.organization.as_deref(), Some("Example"));
    assert_eq!(
        developer.organization_url.as_deref(),
        Some("https://example.org")
    );
    assert_eq!(developer.roles, ["maintainer", "developer"]);
    assert_eq!(developer.timezone.as_deref(), Some("UTC"));
    assert_eq!(developer.properties["contact.preferred"], "email");
    let scm = pom.scm.as_ref().unwrap();
    assert_eq!(
        scm.connection.as_deref(),
        Some("scm:git:https://example.org/demo.git")
    );
    assert_eq!(
        scm.developer_connection.as_deref(),
        Some("scm:git:ssh://example.org/demo.git")
    );
    assert_eq!(scm.tag.as_deref(), Some("${revision}"));
    assert_eq!(scm.url.as_deref(), Some("https://example.org/demo"));
    let json = serde_json::to_value(&pom).unwrap();
    assert_eq!(json["dependencies"][0]["type"], "test-jar");
    assert_eq!(serde_json::from_value::<MavenPom>(json).unwrap(), pom);
}

#[test]
fn minimal_pom_and_namespace_boundaries() {
    let minimal = MavenPom::parse("<project/>").unwrap();
    assert!(minimal.direct_dependencies().is_empty());
    assert!(minimal.properties.is_empty());
    assert_eq!(minimal.parent, None);
    assert_eq!(minimal.packaging, None);
    let pom = MavenPom::parse("<m:project xmlns:m='http://maven.apache.org/POM/4.0.0' xmlns:f='urn:foreign'><m:artifactId>real</m:artifactId><f:artifactId>not-real</f:artifactId><m:properties><m:custom.name>value</m:custom.name></m:properties><f:dependencies>ignored</f:dependencies></m:project>").unwrap();
    assert_eq!(pom.artifact_id.as_deref(), Some("real"));
    assert_eq!(pom.properties["custom.name"], "value");
    assert!(pom.dependencies.is_empty());
    let metadata = MavenMetadata::parse("<m:metadata xmlns:m='http://maven.apache.org/METADATA/1.1.0'><m:versioning><m:versions><m:version>1</m:version></m:versions></m:versioning></m:metadata>").unwrap();
    assert_eq!(metadata.versions(), ["1"]);
    assert!(MavenPom::parse("<project xmlns='urn:foreign'/>").is_err());
    assert!(MavenMetadata::parse("<metadata xmlns='urn:foreign'/>").is_err());
    assert!(MavenPom::parse("<project xmlns='http://maven.apache.org/POM/4.0.&#48;'/>").is_ok());
}

#[test]
fn malformed_xml_wrong_roots_dtd_and_trailing_content_are_rejected() {
    for root in ["project", "metadata"] {
        let parse = |xml: &str| {
            if root == "project" {
                MavenPom::parse(xml).map(|_| ())
            } else {
                MavenMetadata::parse(xml).map(|_| ())
            }
        };
        for invalid in [
            String::new(),
            "<wrong/>".into(),
            format!("<{root}>"),
            format!("<{root}><a></{root}>"),
            format!("<{root}/><{root}/>"),
            format!("<{root}/>trailing"),
            format!("prefix<{root}/>"),
            format!("<{root}/>\u{a0}"),
            format!("<!DOCTYPE {root}><{root}/>"),
            format!(
                "<!DOCTYPE {root} [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><{root}>&x;</{root}>"
            ),
            format!("<{root}>&unknown;</{root}>"),
            format!("<{root}>\u{1}</{root}>"),
            format!("<{root}>&#0;</{root}>"),
            format!("<{root}>&#xD800;</{root}>"),
            format!("<{root}>&#+65;</{root}>"),
            format!("<{root}>&#x+41;</{root}>"),
            format!("<{root}>]]></{root}>"),
            format!("<{root}><!-- bad -- comment --></{root}>"),
            format!("<{root} a='1' a='2'/>"),
            format!("<{root} a='<'/>"),
            format!("<{root} a='&#0;'/>"),
            format!("<{root} xmlns:p='urn:x' xmlns:q='urn:x' p:a='1' q:a='2'/>"),
            format!("<{root} xmlns:p=''/>"),
            format!("<{root}><xmlns:invalid/></{root}>"),
            format!("<{root} xmlns='http://www.w3.org/2000/xmlns/'/>"),
            format!("<{root}><p:unknown/></{root}>"),
            format!("<{root} p:unknown='1'/>"),
            format!("<{root}><1bad/></{root}>"),
            format!("<{root}><a:b:c/></{root}>"),
            format!("<{root}/><?xml version='1.0'?>"),
            format!(" <?xml version='1.0'?><{root}/>"),
            format!("<?xml version='1.0' unknown='x'?><{root}/>"),
            format!("<?xml version='1.0' version='1.0'?><{root}/>"),
            format!("<?xml version='1.1'?><{root}/>"),
            format!("<?xml version='1.0' encoding='ISO-8859-1'?><{root}/>"),
            format!("<?XML bad?><{root}/>"),
            format!("<![CDATA[ ]]><{root}/>"),
        ] {
            assert!(
                matches!(parse(&invalid), Err(NijikaError::Xml { .. })),
                "accepted {invalid:?}"
            );
        }
        assert!(parse(&format!("<?xml version='1.0' standalone='yes'?><!-- before --><{root}/><?after okay?><!-- after -->")).is_ok());
    }
}

#[test]
fn duplicate_known_fields_and_non_scalar_values_are_not_silently_discarded() {
    for xml in [
        "<project><artifactId>a</artifactId><artifactId>b</artifactId></project>",
        "<project><properties><key>a</key><key>b</key></properties></project>",
        "<project><properties><key><nested/></key></properties></project>",
        "<project><dependencies/><dependencies/></project>",
        "<project><version><nested/></version></project>",
        "<project>not-container-text<artifactId>a</artifactId></project>",
    ] {
        assert!(MavenPom::parse(xml).is_err(), "{xml}");
    }
    for xml in [
        "<metadata><versioning/><versioning/></metadata>",
        "<metadata><versioning><latest>a</latest><latest>b</latest></versioning></metadata>",
        "<metadata><versioning><versions><version><nested/></version></versions></versioning></metadata>",
        "<metadata><version>1-SNAPSHOT</version><versioning><latest>2</latest></versioning></metadata>",
    ] {
        assert!(MavenMetadata::parse(xml).is_err(), "{xml}");
    }
}

#[test]
fn xml_entities_newline_normalization_and_nesting_boundary() {
    let pom = MavenPom::parse("<project><name>&lt;&#65;&#x42;&amp;&quot;&apos;</name><description>a\r\nb\rc</description></project>").unwrap();
    assert_eq!(pom.name.as_deref(), Some("<AB&\"'"));
    assert_eq!(pom.description.as_deref(), Some("a\nb\nc"));
    for depth in [127, 128] {
        let xml = format!(
            "<project>{}{}</project>",
            "<unknown>".repeat(depth),
            "</unknown>".repeat(depth)
        );
        assert_eq!(MavenPom::parse(&xml).is_ok(), depth == 127);
    }
}
