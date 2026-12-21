# WASM JavaScript 集成测试

这里的 Vitest 用例测试 Node 和浏览器中的 Nijika WASM 接口。

## 环境

- Rust、WASM target、wasm-pack 和 Node/pnpm 版本见 [WASM 构建说明](../docs/zh_cn/wasm.md#构建-wasm)。测试使用稳定版 Rust，`wasm-pack` 须在 PATH 上。
- Vitest Preview 需要可见浏览器。独立的 Rust 浏览器测试则需要 Chrome 和匹配的 ChromeDriver。

## 命令

在仓库根目录执行以下命令。只想跑 Node 测试，可在 `pnpm test` 后停下。

```sh
cd wasm
pnpm install
pnpm test
pnpm run build:wasm:web
pnpm run typecheck
```

`pnpm test` 把 Node WASM 构建到 `wasm/pkg/`，然后运行 `tests/*.test.ts`。测试使用本地 XML 和 HTTP fixture，不访问远端 Maven 仓库。

`typecheck` 会读取 Node 和 web 包的声明文件。因此，干净检出后要先完成 `pnpm test` 中的 Node 构建和 `build:wasm:web`。

```sh
pnpm run build:wasm          # web 和 bundler 发布包
pnpm run build:wasm:bundler
pnpm run test:browser
```

`build:wasm` 同时构建 web 和 bundler 包；只需 bundler 包时，执行 `build:wasm:bundler`。产物位置见 [WASM 构建说明](../docs/zh_cn/wasm.md#构建-wasm)。

`test:browser` 用 wasm-bindgen 在 headless Chrome 中运行 Rust 浏览器测试。CI 使用这套独立测试，不运行下面的 Vitest Preview。

## 浏览器预览

```sh
pnpm run test:preview
```

Preview 先构建 web WASM，再以 watch 模式启动 Vitest UI。如果没有自动打开浏览器，访问终端显示的地址。修改 `tests/browser/*.test.ts` 后会重新运行；按 Ctrl+C 停止。

浏览器用例覆盖 WASM 初始化、Metadata/POM 解析、版本筛选、兼容性状态（含 `skip`）和 Fetch。Fetch 只访问预览服务上的同源 XML fixture；预览服务不代理外部仓库，也不能绕过 CORS。Preview 不支持 headless。

开发约定、版本升级注意事项和完整验证清单见 [AGENTS.md](../AGENTS.md)。
