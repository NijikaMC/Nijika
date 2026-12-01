//! Live HTTP example; unlike ordinary tests, this requires network access.
#[cfg(all(feature = "native-http", not(target_arch = "wasm32")))]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use nijika_core::{
        MavenCoordinate, MavenRepository, Resolver,
        minecraft::{MinecraftVersionStrategy, filter_minecraft_versions},
        resolver::{QueryOptions, ReqwestTransport},
    };

    let mut resolver = Resolver::new(ReqwestTransport::new());
    resolver.set_options(QueryOptions {
        timeout_ms: 15_000,
        retries: 2,
        concurrency: 4,
    })?;
    resolver.add_repository(MavenRepository::new(
        "neoforge",
        "https://maven.neoforged.net/releases/",
    )?)?;
    let coordinate = MavenCoordinate::new("net.neoforged", "neoforge", None)?;
    // None queries every enabled repository; Some("neoforge") selects one.
    let result = resolver.get_versions(&coordinate, None).await?;
    for failure in &result.errors {
        eprintln!("repository {}: {}", failure.repository, failure.error);
    }
    if result.successful_repositories.is_empty() {
        return Err(std::io::Error::other("no repository query succeeded").into());
    }
    for version in &result.versions {
        println!("{} from {:?}", version.version, version.repositories);
    }
    let versions = result
        .versions
        .iter()
        .map(|entry| entry.version.clone())
        .collect::<Vec<_>>();
    let matches = filter_minecraft_versions(
        &versions,
        "1.21.1",
        MinecraftVersionStrategy::NeoForge,
        None,
    )?;
    println!("Minecraft compatibility: {matches:?}");
    Ok(())
}

#[cfg(any(not(feature = "native-http"), target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "query requires a native target and the native-http feature",
    )
    .into())
}
