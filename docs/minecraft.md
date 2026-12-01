# Minecraft compatibility

Choose a strategy in [`examples/config.json`](../../examples/config.json), or pass one directly to `filterMinecraftVersions`. Batch results preserve the input order and duplicates. For `queryDependency`, `result.versions` contains the full version list and `matches` has one annotation per version.

- `compatible`: the strategy found a match for the target Minecraft version.
- `incompatible`: the strategy found a mismatch.
- `unknown`: the strategy lacks enough information to decide.
- `skip`: the strategy does not check compatibility. `fabricloader`, `gradleplugin`, and the default strategy `none` return this status. For these strategies, the target Minecraft version may be an empty string.

Neither `skip` nor `unknown` confirms compatibility.

| Dependency | Strategy | What it checks |
| --- | --- | --- |
| Minecraft Forge | `forge` | A Minecraft version prefix, such as `1.21.1` in `1.21.1-52.0.1` |
| [NeoForge](https://docs.neoforged.net/docs/gettingstarted/versioning) | `neoforge` | The 20.x/21.x schemes such as `21.1.x` for `1.21.1`, and the four-part 26.x scheme such as `26.1.0.N` for `26.1` and `26.1.2.N` for `26.1.2` |
| NeoForge for 1.20.1 | `legacyneoforge` | `1.20.1-47.x` and bare `47.x` in `net.neoforged:forge` |
| Fabric Loader / Quilt Loader | `fabricloader` | Returns `skip`; the two loaders keep their own dependency IDs, coordinates, and repositories |
| Fabric API | `fabricapi` | The Minecraft version suffix in `API_VERSION+MC_VERSION` |
| Fabric Loom / Gradle plugins | `gradleplugin` | Returns `skip` (Rust strategy: `GradlePlugin`) |
| Yarn / Quilt Mappings | `yarn` / `quiltmappings` | The Minecraft version in `MC_VERSION+build.N`; build numbers are separate for each Minecraft version |

## Custom strategies

`prefix` and `suffix` match literal text and default to the target Minecraft version. `regex` requires a nonempty expression and is unanchored unless you add `^` and `$`. All three accept `{mc}`; the substitution is escaped when used inside a regex.
