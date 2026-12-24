# AGENTS.md

These instructions apply to the entire Nijika repository. Run commands from the repository root unless a section says otherwise. Start with the smallest check that covers the change, and report what you actually verified.

## Where to make changes

| Area | Source of truth |
| --- | --- |
| Rust edition, minimum Rust version, workspace version and shared dependencies | [Cargo.toml](Cargo.toml) |
| Node.js requirements, pnpm version, JavaScript dependencies and scripts | [wasm/package.json](wasm/package.json) |
| CI runners, caches and lockfile paths | [CI workflow](.github/workflows/ci.yml) |
| npm release trigger and package selection | [Publish workflow](.github/workflows/publish-npm.yml) |

- [nijika-core](crates/nijika-core/src/) owns Maven coordinates, XML parsing, version ordering, Minecraft compatibility and multi-repository queries. Keep the shared query logic in `resolver.rs` and the native HTTP adapter in `resolver/native.rs`.
- [nijika-wasm](crates/nijika-wasm/src/) exposes Core through wasm-bindgen. Keep standalone exports in `bindings.rs`, the asynchronous `MavenClient` in `bindings/client.rs` and Fetch in `transport.rs`. Reuse Core's parsers and filters. Edit [types.d.ts](crates/nijika-wasm/src/types.d.ts) for TypeScript declarations.
- [wasm/](wasm/) is a standalone pnpm/Vitest test project, not an application. Put Node tests in `wasm/tests/*.test.ts`, browser preview tests in `wasm/tests/browser/` and JavaScript fixtures in `wasm/tests/fixtures/`.
- Keep Rust tests and fixtures in the owning crate's `tests/` directory, including wasm-bindgen browser tests. Do not point Cargo `[[test]]` entries into the JavaScript project.
- Put configuration and browser examples in [examples/](examples/) and Rust examples in [crates/nijika-core/examples/](crates/nijika-core/examples/).

Never edit generated files under `target/`, `crates/nijika-wasm/pkg*/`, `wasm/pkg/` or `wasm/node_modules/`. Change the source or build script instead.

## Maven data and version ordering

- Revalidate coordinates whenever you generate a path. Callers can mutate public fields, and Serde can bypass constructors.
- Distinguish artifact metadata from version-level snapshot metadata. Preserve raw POM fields and literal expressions such as `${property}`. Do not describe a parsed POM as an effective POM.
- Treat property interpolation, parent inheritance, `dependencyManagement`, BOM imports and transitive resolution as separate features. Only claim support for what the code implements.
- Use Maven ordering, not SemVer. Preserve nested version components when removing neutral items: `0-2` sorts before `1` and is not equal to `2`. Do not classify unfamiliar formats as stable.
- Read published versions from Maven repositories. Configuration supplies repository endpoints and dependency rules. Do not hardcode ecosystem repository lists or version results in Core.

## Minecraft compatibility

`Compatible` and `Incompatible` require evidence. Return `Unknown` when the version lacks reliable target information and `Skip` when the strategy does not check compatibility. Neither means a confirmed match or mismatch.

- `FabricLoader` (including Quilt Loader), `GradlePlugin` and `None` must return `Skip` for every version in both single and batch calls. Never infer a Minecraft target from those dependencies' own versions.
- Keep `LegacyNeoForge` separate from `NeoForge`. Use the same `MC+build.N` parser for `QuiltMappings` and `Yarn`. Return `Unknown` for unrecognized encodings.
- Preserve input order and duplicates in batch results. Configured queries must return the full `result.versions` list with one `matches` entry at the same index for each version.
- Validate custom patterns after substituting `{mc}`, even for an empty batch. Escape the target in regex patterns. An empty expanded expression must return `invalidConfig`, not match every version.

## Transport and public APIs

Gate native HTTP dependencies on both the `native-http` feature and a non-`wasm32` target. Native and WASM clients must share the query flow through `Transport`. Timeouts must cover the response body. Keep retries bounded, enforce concurrency limits per query and preserve partial failures and source repositories.

Never expose credentials or request URLs in diagnostics. Do not persist credentials or add a public CORS proxy. A browser network error alone does not establish a CORS failure.

When a public API changes, update Core, the WASM bindings, TypeScript declarations, callers, contract tests, examples and documentation together. Use camelCase for JSON fields and explicit TypeScript types for structured results. Do not use `any` to hide a missing contract.

## WASM builds and outputs

Make sure Rust, the linker and `wasm-pack` are on `PATH`. On Windows, use MSVC Build Tools or MinGW-w64 to match the Rust toolchain. WASM builds require the `wasm32-unknown-unknown` target.

Use [wasm/build-wasm.mjs](wasm/build-wasm.mjs) to build the packages. `wasm-pack` copies the [WASM crate README](crates/nijika-wasm/README.md) into each package, and the script adds the root `LICENSE`. Without arguments it builds both web and bundler packages. To build one target, use the corresponding command:

| Command | Output | Consumer |
| --- | --- | --- |
| `node wasm/build-wasm.mjs web` | `crates/nijika-wasm/pkg-web/` | Browser imports and Vitest Preview |
| `node wasm/build-wasm.mjs bundler` | `crates/nijika-wasm/pkg-bundler/` | npm consumers with a WASM-aware bundler |
| `node wasm/build-wasm.mjs nodejs` | `wasm/pkg/` | Node integration tests |

Keep the output directories separate. Direct `wasm-pack build` calls for `web` and `bundler` both default to `pkg/`, so the second build can overwrite the first.

### JavaScript dependencies and scripts

- Use the pnpm version pinned in `packageManager`. Let pnpm update [wasm/pnpm-lock.yaml](wasm/pnpm-lock.yaml), the only JavaScript lockfile. Do not edit it by hand or add another package manager's lockfile.
- Declare packages used by TypeScript directly. Keep Vite as a direct dependency because `vite/client` supplies types for `?raw` fixture imports.
- Keep the builds explicit in `test` (Node) and `test:preview` (web). Do not rely on implicit pre/post hooks. Update CI and release workflows when scripts or lockfile paths change.
- Keep the generated CommonJS loader external in [vitest.config.ts](wasm/vitest.config.ts). Node loads the adjacent `.wasm` file directly, without a native extension. Do not bundle this loader as a browser module.
- On a clean checkout, generate both Node and web declarations before `typecheck`. Running Node tests alone does not generate the web declarations.

## Verification

For documentation-only changes, check links, commands and examples. Do not rebuild WASM just to refresh a packaged README.

Use local XML and HTTP fixtures for routine tests. Never depend on a live Maven repository. Run Node integration tests serially because they share HTTP counters and some replace global Fetch. Restore shared state after each test. Use real sockets and timers for timeout tests.

### CI checks

Use the relevant commands below. Native `cargo test` does not run wasm-bindgen browser tests. The headless Chrome command requires a matching ChromeDriver.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo check -p nijika-core
cargo check -p nijika-core --no-default-features
pnpm --dir wasm install --frozen-lockfile
pnpm --dir wasm run build:wasm:web
pnpm --dir wasm run build:wasm:bundler
pnpm --dir wasm test
pnpm --dir wasm run typecheck
wasm-pack test --headless --chrome crates/nijika-wasm
```

To check the minimum supported Rust version locally, install the matching toolchain and WASM target. Select the toolchain explicitly so the repository's `stable` override does not take precedence.

```sh
cargo +1.85.0 check --locked --workspace --all-targets
cargo +1.85.0 check --locked -p nijika-wasm --target wasm32-unknown-unknown --all-targets
```

### Interactive browser preview

After changing web WASM, Fetch or Preview, run `pnpm --dir wasm run test:preview`. Open the UI in a real browser, confirm that the relevant tests ran and inspect failures and browser errors. Starting the server alone is not a pass. State which browsers you tested and which you did not, including Firefox and Safari.

Keep `headless: false` and watch mode in [vitest.browser.config.ts](wasm/vitest.browser.config.ts). Preview serves local XML fixtures only. Do not proxy external repositories or use Preview as a headless CI runner.

Keep `vitest`, `@vitest/browser-preview` and `@vitest/ui` on the same exact version (currently `4.1.12`). Upgrade them together and verify the result in a real browser. Fix command errors such as `__vitest_viewport` rather than suppressing them.

## Documentation and releases

Keep the project overview and entry points in [README.md](README.md), API usage and limitations in [docs/](docs/index.md), and JavaScript test instructions in [wasm/README.md](wasm/README.md). Keep development rules and compatibility decisions here. Leave migration notes, one-off test counts and local temporary paths out of user documentation.

`nijika-core` ships as an independent Rust crate. Keep its fixtures inside the crate. Every WASM package must include the `.wasm` binary, JavaScript bindings, TypeScript declarations, README and license. Exclude tests and credentials from runtime packages.

**Publishing a GitHub Release or manually running the Publish npm package workflow triggers an npm publish.** A manual run uses the workspace version from the selected ref. For tag refs, the tag without its leading `v` must match `[workspace.package].version`. The generated npm package version must always match the workspace version.

Before either action, verify the package name and version are available, inspect the package contents and confirm publishing permissions. Do not assume a name is reserved.

Use [npm Trusted Publishing](https://docs.npmjs.com/trusted-publishers/) on GitHub-hosted runners. Grant `id-token: write` only to the publish job. It publishes the verified `crates/nijika-wasm/pkg-bundler/` artifact as the public `nijika-wasm` package without a stored npm token. npm generates provenance automatically. The web and Node builds are for verification only.

In the npm package settings, authorize direct `npm publish` from GitHub Actions for `NijikaMC/Nijika` and the workflow filename `publish-npm.yml`. Leave the environment name blank. Keep the WASM crate's `repository` URL in sync with the GitHub repository.
