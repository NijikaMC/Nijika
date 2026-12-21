# AGENTS.md

用户把重要的任务交给你，是因为他相信你。要配得上这份信任。别敷衍了事，别贪图省事。每一次交流、每一项任务，都是展示你能力的机会。你能把工作做得非常出色，那为什么只求及格就好？

## 适用范围与依据

本文件适用于整个仓库，规定开发约束、验证流程和发布边界。

- 项目简介和文档入口见 [README.md](README.md)；API 用法和功能限制见 [docs/](docs/)，JavaScript 测试工程的操作说明见 [wasm/README.md](wasm/README.md)。
- Rust Edition、最低 Rust 版本和公共依赖以根 [Cargo.toml](Cargo.toml) 为准。
- Node.js 要求、pnpm 版本、JavaScript 依赖和入口脚本以 [wasm/package.json](wasm/package.json) 为准。
- CI 的运行环境、缓存和锁文件路径以 [.github/workflows/ci.yml](.github/workflows/ci.yml) 为准。

## 目录职责与维护入口

- `crates/nijika-core/`：平台无关的坐标、XML、版本、兼容性和多仓库查询逻辑。共享查询位于 `src/resolver.rs`，仅由 `native-http` 启用的原生 HTTP 适配器位于 `src/resolver/native.rs`。
- `crates/nijika-wasm/`：wasm-bindgen 绑定、浏览器 Fetch、序列化和 TypeScript 声明。独立函数位于 `src/bindings.rs`，异步查询客户端位于 `src/bindings/client.rs`。必须复用 Core，不得复制解析或筛选算法。
- `wasm/`：独立的 pnpm/Vitest 测试工程，不是业务前端。Node 用例放在 `wasm/tests/*.test.ts`，Preview 用例放在 `wasm/tests/browser/`，JavaScript fixture 放在 `wasm/tests/fixtures/`。
- `crates/nijika-core/tests/`、`crates/nijika-wasm/tests/`：各 crate 的 Rust 测试与本地 fixture。Rust 浏览器测试必须留在所属 crate，不得用跨目录 Cargo `[[test]]` 指向 JavaScript 工程。
- `examples/`、`crates/nijika-core/examples/`：配置、浏览器调用和 Rust 示例。

`target/`、`crates/nijika-wasm/pkg*/`、`wasm/pkg/` 和 `wasm/node_modules/` 是生成目录，不得作为源码维护入口。

WASM 构建入口是 `wasm/build-wasm.mjs`，负责生成绑定并复制根目录 README/LICENSE。TypeScript 声明的维护入口是 `crates/nijika-wasm/src/types.d.ts`，不得手工修改生成包中的声明文件。

## 实现约束

### Maven 数据与兼容性

- 生成路径时必须重新校验 Maven 坐标，覆盖公开字段被修改或经 Serde 反序列化的情况，不得仅依赖构造函数校验。
- 必须区分 Artifact Metadata 与 Snapshot Metadata。原始 POM 必须保留 `${property}` 和原始字段，不得将解析结果称为 Effective POM。
- 属性插值、Parent 继承、dependencyManagement 应用、BOM import 和传递依赖解析是不同能力；未实现的能力不得宣称支持。
- Maven 版本比较不得替换为 SemVer。未知版本格式不得自动标为稳定版。
- Minecraft 兼容性状态为 Compatible/Incompatible/Unknown/Skip。Unknown 表示缺少可靠数据，Skip 表示策略不执行检查；不得把两者当作已确认兼容或不兼容。
- `FabricLoader`（含 Quilt Loader）、`GradlePlugin` 和 `None` 策略必须为每个版本返回 Skip，单项和批量查询保持一致。批量结果保留输入顺序及重复项，配置查询保留完整的 `result.versions` 和逐项对应的 `matches`。不得仅凭这些依赖自身的版本推断 Minecraft 兼容性。
- `LegacyNeoForge` 与现代 `NeoForge` 必须保持独立策略。`QuiltMappings` 与 Yarn 复用已知的 `MC+build.N` 格式解析；未知格式保持 Unknown。
- 版本数据必须来自 Maven 仓库，仓库端点和依赖规则由配置提供。不得在 Core 中硬编码版本结果或生态仓库列表。

### 网络、安全与公共 API

- 原生网络依赖必须同时通过 feature 和 target 条件隔离，不得进入浏览器 WASM 构建。
- Native 与 WASM 必须通过 `Transport` 共享查询流程，保留覆盖响应体的超时、有界重试、每次查询的并发限制、部分失败结果和来源仓库信息。
- 不得泄露认证信息或请求 URL，不得持久化凭据，不得引入公共 CORS 代理。证据不足时，不得将浏览器网络错误断言为 CORS。
- 修改公共 API 时，必须同步检查并更新 Core、WASM、TypeScript 类型、调用方、契约测试、示例和文档。JSON 字段必须使用 camelCase，不得用 `any` 掩盖复杂返回结构。

## JavaScript 依赖与构建

- 必须使用 `wasm/package.json` 的 `packageManager` 指定的 pnpm 版本，只维护 `wasm/pnpm-lock.yaml`。依赖变更必须通过 pnpm 更新锁文件，不得手工改写锁文件结构或新增其他包管理器的锁文件。
- TypeScript 使用的包必须直接声明依赖，不得依赖其他包的依赖提升。`vite/client` 为 `?raw` fixture 导入提供类型，必须保留对应的直接 Vite 依赖。
- `test` 和 `test:preview` 必须显式先构建各自的 Node/web WASM 包，不得依赖隐式 pre/post hooks。
- Node 测试包输出到 `wasm/pkg/`，不依赖原生扩展，通过原生 Node 加载器读取相邻 `.wasm` 文件。必须保留 Vitest 的外部化配置，不得将该 CommonJS 加载器当作浏览器模块处理。
- 类型检查同时依赖 Node 和 web 包的声明文件。仅运行 Node 测试不能替代 web 构建；干净检出时必须先生成两种声明，再运行 `typecheck`。
- 修改入口脚本或锁文件位置时，必须同步更新 CI 配置。

### 构建环境与 WASM 产物

Windows 原生构建需要与 Rust 工具链匹配的 MSVC Build Tools 或 MinGW-w64。执行构建前，必须确保 Rust、链接器和 `wasm-pack` 均位于 PATH。

`wasm/build-wasm.mjs` 默认构建 web 和 bundler 包。需要单独构建目标时，从仓库根目录执行：

```sh
node wasm/build-wasm.mjs web
node wasm/build-wasm.mjs bundler
node wasm/build-wasm.mjs nodejs
```

直接运行 `wasm-pack build crates/nijika-wasm --target web` 或 `--target bundler` 时，默认写入同一个 `pkg/` 目录，后一次构建会覆盖前一次。维护构建入口时，必须显式隔离不同目标的产物目录。

## 浏览器预览

- Vitest、`@vitest/browser-preview`、`@vitest/ui` 必须使用匹配的版本，当前固定为 4.1.12。升级时必须一起调整并在真实浏览器验证，不得只确认服务器启动或屏蔽 `__vitest_viewport` 等命令错误。
- Preview 必须保留 `headless: false` 和 watch 模式，不得作为 headless CI 运行器。
- 预览服务器只提供本地 XML fixture，不得代理外部仓库。

## 验证要求

先运行覆盖改动的最小检查，再按需要运行完整验证。纯文档改动只核对引用、命令和示例，不得仅为同步生成包的 README 副本额外构建 WASM。

### 与 CI 对齐的完整检查

以下命令均从仓库根目录执行。执行 WASM 命令前，必须具备 `wasm32-unknown-unknown` target，并确保 `wasm-pack` 位于 PATH。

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

### 测试环境与结果说明

- 普通测试必须使用本地 XML 和 HTTP fixture，不得依赖实时 Maven 仓库。
- Node 集成用例共享 HTTP 计数，部分用例会临时替换全局 Fetch。必须串行执行并恢复状态；真实 socket 超时不得用假定时器替代。
- 原生 `cargo test` 不执行 wasm-bindgen 浏览器用例，不得将原生测试通过当作浏览器验证。Rust Chrome 测试需要匹配的 ChromeDriver。
- 修改 web WASM、Fetch 或 Preview 后，必须运行 `pnpm --dir wasm run test:preview`，在真实浏览器确认用例执行、结果和错误。
- 未实测的 Firefox、Safari 或其他环境必须明确说明，不得宣称已验证。

## 文档与发布

- README 保留简介和使用入口；`docs/` 维护用法、API 行为和功能限制；本文件维护开发约束、验证流程和兼容性决策；`wasm/README.md` 维护测试工程的操作说明。
- 不得将迁移过程、单次测试统计或本机临时路径写入使用文档。
- `nijika-core` 作为独立 crate 发布，Rust fixture 必须随 crate 保存。
- `nijika-wasm` 通过 wasm-pack 生成 npm 包。每种 WASM 构建包必须包含 WASM、JS、TypeScript 声明、README 和 LICENSE，测试和认证信息不得进入运行时产物。
- 发布前必须检查包名可用性、产物内容和发布权限，不得假设名称已经预留。仓库不自动发布。
