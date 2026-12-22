# WASM 使用

## 构建 WASM

构建需要 Rust 1.85+、Node.js 22.12+（22.x）或 24+、pnpm 12.16.1 和 wasm-pack。在仓库根目录运行：

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
pnpm --dir wasm install
pnpm --dir wasm run build:wasm
```

产物位于 `crates/nijika-wasm/`：浏览器直接加载 `pkg-web`，支持 WASM 的构建工具使用 `pkg-bundler`。如果只需要其中一个包，把最后一条命令中的 `build:wasm` 换成 `build:wasm:web` 或 `build:wasm:bundler`。

在 Windows 上，Rust 的 MSVC 工具链需要 MSVC Build Tools，GNU 工具链需要 MinGW-w64。请确保能在 `PATH` 中找到链接器。

## 浏览器调用

在仓库根目录的 HTML 页面里，用 `<script type="module">` 运行下面的示例。静态服务器以仓库根目录为站点根目录，通过 HTTP 提供文件，并为 `.wasm` 返回 `application/wasm`。不要用 `file://` 打开页面。

先调用 `await init()`，再使用 web 包的 API。示例会访问配置中的 NeoForge 仓库；远端请求仍受 [CORS](maven.md#缓存与-cors) 限制。

```js
import init, {
  MavenClient, parseMavenMetadata, parseMavenPom,
  compareMavenVersions, sortMavenVersions,
  filterMavenVersions, filterMinecraftVersions,
} from "./crates/nijika-wasm/pkg-web/nijika_wasm.js";

await init();
const metadata = parseMavenMetadata(
  "<metadata><versioning><versions><version>1.0</version></versions></versioning></metadata>",
);
if (metadata.kind === "artifact") console.log(metadata.versions);
console.log(parseMavenPom("<project><artifactId>demo</artifactId></project>"));
console.log(compareMavenVersions("1.0-rc1", "1.0")); // -1
console.log(sortMavenVersions(["1.0", "1.0-rc1", "1.1"]));
console.log(filterMavenVersions(["1.0", "1.0-rc1"], { stableOnly: true }));
console.log(filterMinecraftVersions(["21.1.2"], "1.21.1", "neoforge"));

const response = await fetch("./examples/config.json");
if (!response.ok) throw new Error(`configuration HTTP ${response.status}`);
const client = MavenClient.fromConfig(await response.json());
client.setOptions({ timeoutMs: 15000, retries: 2, concurrency: 4 });
try {
  const { result, matches } = await client.queryDependency("neoforge", "1.21.1");
  console.log(result.versions, result.successfulRepositories, matches);
  // 这些不是 Promise rejection：部分或全部远端失败均须检查 errors。
  for (const failure of result.errors) console.warn(failure.repository, failure.error);
} catch (error) {
  console.error("invalid query/configuration", error);
} finally {
  client.free();
}
```

`fromConfig` 接收 JS 对象。如果手上是 JSON 文本，先用 `JSON.parse`。不使用配置文件时，也可以创建 `MavenClient`，再用 `addRepository()` 添加仓库。

## 常用 API

| JS / TypeScript API | 返回值 |
| --- | --- |
| `getVersions(group, artifact, repository?)` | `Promise<MavenQueryResult>` |
| `getMetadata(group, artifact, repository, version?)` | `Promise<MavenMetadata>` |
| `getPom(group, artifact, version, repository)` | `Promise<MavenPom>` |
| `queryDependency(id, minecraftVersion)` | `Promise<{ dependency, result, matches }>` |
| `filterMinecraftVersions(versions, mc, strategy, pattern?)` | `MinecraftVersionMatch[]`，按输入顺序标注兼容性 |

JS/JSON 字段使用 camelCase。`MavenQueryResult` 返回查询坐标、版本及其来源（`version`、`repositories`、`stable`）、`errors` 和 `successfulRepositories`。完整类型见 [`types.d.ts`](../../crates/nijika-wasm/src/types.d.ts)；`matches` 中各状态的含义见 [Minecraft 兼容性规则](minecraft.md)。

抛出的 `NijikaError` 是带 `code` 和 `details` 的 `Error`；查询结果里的 `errors[].error` 是普通对象。哪些错误会出现在结果里、哪些会让调用失败，见[仓库与结果](maven.md#仓库与结果)。

## Vite、Vue 3、VitePress / SSR

不要在 SSR 入口静态导入 web 包。Vue 组件可以在 `onMounted` 中动态导入，再初始化 WASM；VitePress 里将组件放进 `<ClientOnly>`。若把 `pkg-web` 放到 `public/nijika-wasm/`，用 `import.meta.env.BASE_URL` 拼接部署路径。[`browser.ts`](../../examples/browser.ts) 展示了模块加载后如何创建客户端、查询和释放资源。

`pkg-bundler` 交给支持 WASM 的构建工具加载，不调用 web 包的默认 `init()`。浏览器需要 WebAssembly、Fetch 和 AbortController。
