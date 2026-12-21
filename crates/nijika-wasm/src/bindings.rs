mod client;

pub use client::MavenClient;

use std::cmp::Ordering;

use nijika_core::{
    MavenMetadata, MavenPom, NijikaError,
    minecraft::{MinecraftVersionStrategy, filter_minecraft_versions},
    version::{VersionFilter, compare_versions, filter_versions, sort_versions},
};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = include_str!("types.d.ts");

fn serialize<T: Serialize + ?Sized>(value: &T) -> Result<JsValue, JsValue> {
    value
        .serialize(
            &serde_wasm_bindgen::Serializer::new()
                .serialize_maps_as_objects(true)
                .serialize_missing_as_null(true),
        )
        .map_err(|_| {
            error(NijikaError::InvalidConfig {
                message: "value cannot be represented in JavaScript".into(),
            })
        })
}

fn deserialize<T: DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value).map_err(|_| {
        error(NijikaError::InvalidConfig {
            message: "invalid JavaScript input shape".into(),
        })
    })
}

/// Never pass browser exceptions through: their messages can contain private request URLs.
fn error(value: NijikaError) -> JsValue {
    let exception = js_sys::Error::new(&value.to_string());
    exception.set_name("NijikaError");
    if let Ok(details) =
        value.serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true))
    {
        if let Ok(code) = js_sys::Reflect::get(&details, &JsValue::from_str("code")) {
            let _ = js_sys::Reflect::set(&exception, &JsValue::from_str("code"), &code);
        }
        let _ = js_sys::Reflect::set(&exception, &JsValue::from_str("details"), &details);
    }
    exception.into()
}

#[wasm_bindgen(js_name = parseMavenMetadata, skip_typescript)]
pub fn parse_maven_metadata(xml: &str) -> Result<JsValue, JsValue> {
    serialize(&MavenMetadata::parse(xml).map_err(error)?)
}

#[wasm_bindgen(js_name = parseMavenPom, skip_typescript)]
pub fn parse_maven_pom(xml: &str) -> Result<JsValue, JsValue> {
    serialize(&MavenPom::parse(xml).map_err(error)?)
}

#[wasm_bindgen(js_name = compareMavenVersions, skip_typescript)]
pub fn compare_maven_versions(a: &str, b: &str) -> i32 {
    match compare_versions(a, b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

#[wasm_bindgen(js_name = sortMavenVersions, skip_typescript)]
pub fn sort_maven_versions(versions: JsValue) -> Result<JsValue, JsValue> {
    let mut versions: Vec<String> = deserialize(versions)?;
    sort_versions(&mut versions);
    serialize(&versions)
}

#[wasm_bindgen(js_name = filterMavenVersions, skip_typescript)]
pub fn filter_maven_versions(versions: JsValue, filter: JsValue) -> Result<JsValue, JsValue> {
    let versions: Vec<String> = deserialize(versions)?;
    let filter: VersionFilter = deserialize(filter)?;
    serialize(&filter_versions(&versions, &filter))
}

#[wasm_bindgen(js_name = filterMinecraftVersions, skip_typescript)]
pub fn filter_minecraft_versions_js(
    versions: JsValue,
    minecraft_version: &str,
    strategy: JsValue,
    pattern: Option<String>,
) -> Result<JsValue, JsValue> {
    let versions: Vec<String> = deserialize(versions)?;
    let strategy: MinecraftVersionStrategy = deserialize(strategy)?;
    serialize(
        &filter_minecraft_versions(&versions, minecraft_version, strategy, pattern.as_deref())
            .map_err(error)?,
    )
}
