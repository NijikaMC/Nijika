# Maven 数据与仓库查询

## 解析范围

`MavenMetadata` 用 `kind` 区分制品级 `artifact` 和版本级 `snapshot`。前者有 `versions`、`latest` 和 `release`，后者有 `snapshot` 和 `snapshotVersions`。库不补填缺失字段；在 Rust 中，对 Snapshot 调用 `versions()` 会得到空切片。

POM 按原样读取：`${property}` 不展开，`optional` 仍是字符串，`direct_dependencies()` 只返回当前 POM 的直接依赖。库不生成 Effective POM，不合并父 POM，不应用 `dependencyManagement` 或导入 BOM，也不做冲突调解和版本范围求解。即使仓库提供 Snapshot 元数据，`get_pom` 也不会自动定位带时间戳的 Snapshot POM。

`stable` 只反映库是否认得这一发布格式，不能用来判断发布质量或 [Minecraft 兼容性](minecraft.md)。预发行版、未知格式和带构建元数据的版本不会自动标为稳定版。

## 仓库与结果

仓库地址须为不带用户名、密码、查询串或片段的 HTTP(S) URL。库不接收或保存凭据，也不会在错误里附上请求 URL。浏览器 Fetch 省略凭据（`credentials: "omit"`），并拒绝重定向。

查询先按 `priority` 从高到低调度，优先级相同时按仓库 ID 升序。合并结果时，只有字面完全相同的版本才去重；去重后保留所有来源，最后按 Maven 规则升序排列。

Metadata 的类型或文档中声明的坐标与请求不符时，记为 XML 错误。收到非 2xx 状态后，客户端直接处理状态码，不等错误响应体。

查询版本时，仓库请求失败会记在 `errors` 中，即使全部失败也会返回结果。用 `successfulRepositories` 区分「查询成功但没有版本」和「没有仓库查询成功」。如果调用参数无效，或指定的仓库不存在或已停用，调用本身会报错。

## 超时与重试

| 查询参数 | 默认值 | 合法范围 |
| --- | --- | --- |
| `timeoutMs` | 15000 | 1..120000 |
| `retries` | 2 | 0..5 |
| `concurrency` | 4 | 1..64 |

超时覆盖一次请求的响应头和响应体，不包含重试等待或其他仓库的耗时。并发上限分别应用于每次查询。

只重试 `network`、`timeout` 以及 HTTP 408、429 和 5xx。首次重试前等待 200 ms，之后每次翻倍。配置和 XML 错误不会重试。

## 缓存与 CORS

Nijika 不额外缓存响应、不持久化查询结果，也不合并并发请求。浏览器仍按 `Cache-Control` 和 `ETag` 处理 HTTP 缓存；原生 Reqwest 不缓存响应。

WASM 受浏览器 CORS 限制，库不提供公共代理。遇到 `network` 时，先看浏览器网络面板再检查服务端配置：CORS、DNS、TLS 和离线都可能报这个错误。
