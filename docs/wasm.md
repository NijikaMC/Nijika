# WASM usage

## Build WASM

Use Rust 1.85 or newer, Node.js 22.12+ on the 22.x line or Node.js 24+, pnpm 12.16.1, and wasm-pack. Run these commands from the repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
pnpm --dir wasm install
pnpm --dir wasm run build:wasm
```

The build creates `pkg-web` for direct browser imports and `pkg-bundler` for WASM-aware bundlers under `crates/nijika-wasm/`. To build just one package, replace `build:wasm` in the last command with `build:wasm:web` or `build:wasm:bundler`.

On Windows, use MSVC Build Tools for the MSVC Rust toolchain or MinGW-w64 for the GNU toolchain. Make sure the linker is on `PATH`.

## Browser example

Serve the repository root over HTTP and put this example in a `<script type="module">` in an HTML page at the root. Serve `.wasm` files as `application/wasm`; don't open the page with `file://`.

```js
import init, { MavenClient } from "./crates/nijika-wasm/pkg-web/nijika_wasm.js";

await init();
const response = await fetch("./examples/config.json");
if (!response.ok) throw new Error(`Configuration HTTP ${response.status}`);
const client = MavenClient.fromConfig(await response.json());
try {
  const { result, matches } = await client.queryDependency("neoforge", "1.21.1");
  console.log(result.versions, matches);
  for (const { repository, error } of result.errors) console.warn(repository, error);
} finally {
  client.free();
}
```

The example queries the configured NeoForge repository. The remote server must allow requests from your page's origin. `fromConfig` takes a JavaScript object, so parse JSON text before passing it in. To configure a client without a file, use `new MavenClient()` and `addRepository()`.

## Common APIs

| JavaScript / TypeScript API | Return type |
| --- | --- |
| `getVersions(group, artifact, repository?)` | `Promise<MavenQueryResult>` |
| `getMetadata(group, artifact, repository, version?)` | `Promise<MavenMetadata>` |
| `getPom(group, artifact, version, repository)` | `Promise<MavenPom>` |
| `queryDependency(id, minecraftVersion)` | `Promise<{ dependency, result, matches }>` |
| `filterMinecraftVersions(versions, mc, strategy, pattern?)` | `MinecraftVersionMatch[]` in input order |

See [`types.d.ts`](../crates/nijika-wasm/src/types.d.ts) for the full API, including the standalone parsing, comparison, and filtering functions. A thrown or rejected `NijikaError` carries `code` and `details`. Repository failures in a version query go in [`result.errors`](maven.md#repositories-and-results); see [Minecraft compatibility](minecraft.md) for the entries in `matches`.

## Vite, Vue 3, and VitePress SSR

For Vue, dynamically import and initialize the web package on the client, for example in `onMounted`. In VitePress, wrap the component in `<ClientOnly>`. If the web package lives in Vite's `public/` directory, use `import.meta.env.BASE_URL` to build the module URL. [`browser.ts`](../examples/browser.ts) shows the query and cleanup steps after loading. Use `pkg-bundler` with a build tool that supports WASM; that package does not use the web package's `init()` step. Browser use requires WebAssembly, Fetch, and AbortController.

## Local tests

After installing the JavaScript dependencies, run `pnpm --dir wasm test` for Node integration tests or `pnpm --dir wasm run test:preview` for the interactive Vitest browser preview. Both use local fixtures. Type checking (`pnpm --dir wasm run typecheck`) needs declarations from both the Node and web builds. See the [test commands](../wasm/README.md) for the full sequence and the separate headless Chrome tests.
