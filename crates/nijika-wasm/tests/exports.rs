#![cfg(target_arch = "wasm32")]

use nijika_wasm::{
    MavenClient, compare_maven_versions, filter_maven_versions, filter_minecraft_versions_js,
    parse_maven_metadata, parse_maven_pom, sort_maven_versions,
};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn json(value: &str) -> JsValue {
    js_sys::JSON::parse(value).unwrap()
}
fn field(value: &JsValue, key: &str) -> JsValue {
    js_sys::Reflect::get(value, &JsValue::from_str(key)).unwrap()
}

#[wasm_bindgen_test]
fn metadata_and_raw_pom_are_objects_with_exact_nested_fields() {
    let metadata = parse_maven_metadata(include_str!("fixtures/repository.xml")).unwrap();
    assert_eq!(field(&metadata, "kind"), JsValue::from_str("artifact"));
    assert!(field(&metadata, "latest").is_null());
    assert!(js_sys::Array::is_array(&field(&metadata, "versions")));
    let snapshot = parse_maven_metadata(include_str!("fixtures/snapshot.xml")).unwrap();
    assert_eq!(field(&snapshot, "kind"), JsValue::from_str("snapshot"));
    assert_eq!(
        field(&field(&snapshot, "snapshot"), "buildNumber"),
        JsValue::from_f64(7.0)
    );
    let pom = parse_maven_pom(include_str!("fixtures/pom.xml")).unwrap();
    let properties = field(&pom, "properties");
    assert!(!properties.is_instance_of::<js_sys::Map>());
    assert_eq!(field(&properties, "revision"), JsValue::from_str("1.0"));
    assert!(field(&pom, "groupId").is_null());
    let dependencies = js_sys::Array::from(&field(&pom, "dependencies"));
    assert_eq!(
        field(&dependencies.get(0), "optional"),
        JsValue::from_str("${flag}")
    );
    assert_eq!(
        field(&dependencies.get(0), "type"),
        JsValue::from_str("jar")
    );
}

#[wasm_bindgen_test]
fn sorting_filtering_and_compatibility_reuse_core() {
    assert_eq!(compare_maven_versions("1-rc1", "1"), -1);
    assert_eq!(compare_maven_versions("1-final", "1"), 0);
    let sorted = sort_maven_versions(json(r#"["2","1","1-beta"]"#)).unwrap();
    assert_eq!(
        js_sys::JSON::stringify(&sorted).unwrap(),
        r#"["1-beta","1","2"]"#
    );
    let filtered =
        filter_maven_versions(sorted, json(r#"{"stableOnly":true,"maximum":"1"}"#)).unwrap();
    assert_eq!(js_sys::JSON::stringify(&filtered).unwrap(), r#"["1"]"#);
    for strategy in ["fabricloader", "gradleplugin", "none"] {
        let matches = filter_minecraft_versions_js(
            json(r#"["0.16.0","1.21.1+build.1"]"#),
            "",
            JsValue::from_str(strategy),
            None,
        )
        .unwrap();
        assert_eq!(
            js_sys::JSON::stringify(&matches).unwrap(),
            r#"[{"version":"0.16.0","compatibility":"skip"},{"version":"1.21.1+build.1","compatibility":"skip"}]"#
        );
    }
}

#[wasm_bindgen_test]
async fn exported_failures_are_structured_errors_without_urls() {
    let error = parse_maven_metadata("<project/>").unwrap_err();
    assert!(error.is_instance_of::<js_sys::Error>());
    assert_eq!(field(&error, "name"), JsValue::from_str("NijikaError"));
    assert_eq!(field(&error, "code"), JsValue::from_str("xml"));
    assert_eq!(
        field(&field(&error, "details"), "code"),
        JsValue::from_str("xml")
    );
    let mut client = MavenClient::new();
    let error = client
        .add_repository(json(
            r#"{"id":"private","url":"https://user:secret@example.org/"}"#,
        ))
        .unwrap_err();
    assert_eq!(field(&error, "code"), JsValue::from_str("invalidConfig"));
    assert!(
        !field(&error, "message")
            .as_string()
            .unwrap()
            .contains("secret")
    );
    let pending = client.get_versions("../bad".into(), "demo".into(), None);
    // Mutation between Promise creation and execution must not retain a JS borrow.
    client.set_options(json(r#"{"retries":0}"#)).unwrap();
    let error = JsFuture::from(pending).await.unwrap_err();
    assert_eq!(
        field(&error, "code"),
        JsValue::from_str("invalidCoordinate")
    );
}
