//! Self-contained, network-free parsing and ordering example.
use nijika_core::{
    MavenCoordinate, MavenMetadata, MavenPom,
    minecraft::{MinecraftVersionStrategy, filter_minecraft_versions},
    version::{VersionFilter, filter_versions, sort_versions},
};

fn main() -> nijika_core::Result<()> {
    let coordinate = MavenCoordinate::new("net.neoforged", "neoforge", None)?;
    println!("metadata path: {}", coordinate.metadata_path()?);

    let metadata = MavenMetadata::parse(
        r#"<metadata>
          <groupId>net.neoforged</groupId><artifactId>neoforge</artifactId>
          <versioning><versions>
            <version>21.1.2-beta</version><version>21.1.1</version>
            <version>21.1.2</version><version>21.2.1</version>
          </versions></versioning>
        </metadata>"#,
    )?;
    let mut versions = metadata.versions().to_vec();
    sort_versions(&mut versions);
    println!("ascending: {versions:?}");
    let stable = filter_versions(
        &versions,
        &VersionFilter {
            stable_only: true,
            minimum: Some("21.1.1".into()),
            ..VersionFilter::default()
        },
    );
    let matches =
        filter_minecraft_versions(&stable, "1.21.1", MinecraftVersionStrategy::NeoForge, None)?;
    println!("Minecraft compatibility: {matches:?}");

    let pom = MavenPom::parse(
        r#"<project xmlns="http://maven.apache.org/POM/4.0.0">
          <modelVersion>4.0.0</modelVersion>
          <groupId>example</groupId><artifactId>demo</artifactId><version>1.0</version>
          <properties><library.version>2.0</library.version></properties>
          <dependencies><dependency>
            <groupId>example</groupId><artifactId>library</artifactId>
            <version>${library.version}</version><scope>compile</scope>
          </dependency></dependencies>
        </project>"#,
    )?;
    println!("raw properties: {:?}", pom.properties);
    println!("raw direct dependencies: {:?}", pom.direct_dependencies());
    Ok(())
}
