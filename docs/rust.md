# Rust usage

The default `native-http` feature uses Reqwest and Tokio. Set `default-features = false` to parse files without those dependencies or to supply your own `Transport`.

## Quick start

Run either example from the repository root. `offline` does not use the network; `query` contacts a Maven repository.

```sh
cargo run -p nijika-core --example offline
cargo run -p nijika-core --example query --features native-http
```

To use a local checkout in another project, adjust the path in your `Cargo.toml`:

```toml
[dependencies]
nijika-core = { path = "../Nijika/crates/nijika-core" }
```

See [`offline.rs`](../../crates/nijika-core/examples/offline.rs) for parsing and version filtering, and [`query.rs`](../../crates/nijika-core/examples/query.rs) for setting up a `Resolver` and querying repositories.

## Common APIs

| Rust API | Behavior |
| --- | --- |
| `MavenCoordinate::new(group, artifact, Option<String>)` or `"g:a[:v]".parse()` | Validates coordinates and rejects path traversal, control characters, URL escapes, and version ranges. |
| `MavenRepository::new(id, url)` | Creates an enabled repository with priority `0` and no display name. |
| `Resolver::new(transport)` and `add_repository(repository)` | Sets the transport and adds repositories. Repository IDs must be unique. |
| `set_options(QueryOptions { timeout_ms, retries, concurrency })` | Sets the per-attempt timeout, retry count, and per-query concurrency limit. |
| `get_versions(&coordinate, Option<&str>).await` | Takes a coordinate without a version. Queries one repository or all enabled repositories if none is specified. |
| `get_metadata(repository, &coordinate).await` | Reads artifact-level metadata without a version, or version-level metadata when the coordinate includes one. |
| `get_pom(repository, &coordinate).await` | Requires a version and returns the raw POM. |
| `compare_versions(a, b)` and `sort_versions(&mut [String])` | Compare and sort in ascending Maven order. Equivalent versions sort by their original strings; exact duplicates keep their input order. |
| `filter_versions(&[String], &VersionFilter)` | Supports `stable_only`, a literal `prefix`, and inclusive `minimum` and `maximum` bounds. Preserves input order. |
| `NijikaConfig::from_json(json)` and `validate()` | Validate repositories, coordinates, IDs, repository references, and patterns. |

See [Maven data and repository queries](maven.md) for parsing limits, `stable`, and error handling, and [Minecraft compatibility](minecraft.md) for version annotations.
