use js_sys::Promise;
use nijika_core::{
    MavenCoordinate, MavenRepository, Resolver,
    config::{DependencyConfig, NijikaConfig},
    minecraft::{MinecraftVersionMatch, filter_minecraft_versions},
    resolver::{MavenQueryResult, QueryOptions},
};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use super::{deserialize, error, serialize};
use crate::transport::FetchTransport;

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
