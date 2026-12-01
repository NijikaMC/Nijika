use std::cmp::Ordering;

use js_sys::Promise;
use nijika_core::{
    MavenCoordinate, MavenMetadata, MavenPom, MavenRepository, NijikaError, Resolver,
    config::{DependencyConfig, NijikaConfig},
    minecraft::{MinecraftVersionMatch, MinecraftVersionStrategy, filter_minecraft_versions},
    resolver::{MavenQueryResult, QueryOptions},
    version::{VersionFilter, compare_versions, filter_versions, sort_versions},
};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use crate::transport::FetchTransport;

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DependencyQueryResult {
    dependency: DependencyConfig,
    result: MavenQueryResult,
    matches: Vec<MinecraftVersionMatch>,
}

/// Query state is copied synchronously before constructing each Promise. No wasm-bindgen
/// borrow survives an await, including when user Fetch hooks synchronously call this client.
#[wasm_bindgen(skip_typescript)]
pub struct MavenClient {
    resolver: Resolver<FetchTransport>,
    config: NijikaConfig,
}

impl Default for MavenClient {
    fn default() -> Self {
        Self {
            resolver: Resolver::new(FetchTransport),
            config: NijikaConfig::default(),
        }
    }
}

#[wasm_bindgen]
impl MavenClient {
    #[wasm_bindgen(constructor, skip_typescript)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(js_name = addRepository, skip_typescript)]
    pub fn add_repository(&mut self, repository: JsValue) -> Result<(), JsValue> {
        let repository: MavenRepository = deserialize(repository)?;
        self.resolver.add_repository(repository).map_err(error)
    }

    #[wasm_bindgen(js_name = setOptions, skip_typescript)]
    pub fn set_options(&mut self, options: JsValue) -> Result<(), JsValue> {
        self.resolver
            .set_options(deserialize::<QueryOptions>(options)?)
            .map_err(error)
    }

    #[wasm_bindgen(js_name = fromConfig, skip_typescript)]
    pub fn from_config(config: JsValue) -> Result<MavenClient, JsValue> {
        let config: NijikaConfig = deserialize(config)?;
        config.validate().map_err(error)?;
        let mut resolver = Resolver::new(FetchTransport);
        for repository in &config.repositories {
            resolver.add_repository(repository.clone()).map_err(error)?;
        }
        Ok(Self { resolver, config })
    }

    #[wasm_bindgen(js_name = getVersions, skip_typescript)]
    pub fn get_versions(
        &self,
        group: String,
        artifact: String,
        repository: Option<String>,
    ) -> Promise {
        let resolver = self.resolver.clone();
        future_to_promise(async move {
            let coordinate = MavenCoordinate::new(group, artifact, None).map_err(error)?;
            serialize(
                &resolver
                    .get_versions(&coordinate, repository.as_deref())
                    .await
                    .map_err(error)?,
            )
        })
    }

    #[wasm_bindgen(js_name = getMetadata, skip_typescript)]
    pub fn get_metadata(
        &self,
        group: String,
        artifact: String,
        repository: String,
        version: Option<String>,
    ) -> Promise {
        let resolver = self.resolver.clone();
        future_to_promise(async move {
            let coordinate = MavenCoordinate::new(group, artifact, version).map_err(error)?;
            serialize(
                &resolver
                    .get_metadata(&repository, &coordinate)
                    .await
                    .map_err(error)?,
            )
        })
    }

    #[wasm_bindgen(js_name = getPom, skip_typescript)]
    pub fn get_pom(
        &self,
        group: String,
        artifact: String,
        version: String,
        repository: String,
    ) -> Promise {
        let resolver = self.resolver.clone();
        future_to_promise(async move {
            let coordinate = MavenCoordinate::new(group, artifact, Some(version)).map_err(error)?;
            serialize(
                &resolver
                    .get_pom(&repository, &coordinate)
                    .await
                    .map_err(error)?,
            )
        })
    }

    #[wasm_bindgen(js_name = queryDependency, skip_typescript)]
    pub fn query_dependency(&self, id: String, minecraft_version: String) -> Promise {
        let resolver = self.resolver.clone();
        let dependency = self.config.dependency(&id).cloned();
        future_to_promise(async move {
            let dependency = dependency.map_err(error)?;
            let coordinate = MavenCoordinate::new(&dependency.group, &dependency.artifact, None)
                .map_err(error)?;
            let result = resolver
                .get_versions(&coordinate, Some(&dependency.repository))
                .await
                .map_err(error)?;
            let matches = filter_minecraft_versions(
                result.versions.iter().map(|version| &version.version),
                &minecraft_version,
                dependency.strategy,
                dependency.pattern.as_deref(),
            )
            .map_err(error)?;
            serialize(&DependencyQueryResult {
                dependency,
                result,
                matches,
            })
        })
    }
}
