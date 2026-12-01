# Minecraft 兼容性规则

在 [`examples/config.json`](../examples/config.json) 可以查看每种依赖的仓库和匹配策略。批量标注不删版本，也不改变输入顺序；重复项会各自得到一个结果。

- `compatible`：所选策略判定版本匹配目标 Minecraft 版本。
- `incompatible`：所选策略判定不匹配。
- `unknown`：策略尝试判断，但没有足够的信息。
- `skip`：策略不检查，不表示兼容。`fabricloader`、`gradleplugin` 和默认的 `none` 返回此状态，目标 MC 版本可以传空字符串。

`queryDependency` 的 `result.versions` 保留完整版本列表，`matches` 与之逐项对应。由调用方决定是否展示 `unknown` 或 `skip`，不要把它们当成已确认的兼容结果。

| 项目 | 策略 | 匹配依据 |
| --- | --- | --- |
| Minecraft Forge | `forge` | 完整 MC 前缀，如 `1.21.1-52.0.1` |
| [NeoForge](https://docs.neoforged.net/docs/gettingstarted/versioning) | `neoforge` | 识别 20.x/21.x（如 `21.1.x` → `1.21.1`）及 26.x 的四段编码（如 `26.1.0.N` → `26.1`、`26.1.2.N` → `26.1.2`） |
| NeoForge 1.20.1 | `legacyneoforge` | `net.neoforged:forge` 的 `1.20.1-47.x` 和 `47.x` 均匹配 `1.20.1` |
| Fabric / Quilt Loader | `fabricloader` | `skip`，保留各自的依赖 ID、坐标和仓库 |
| Fabric API | `fabricapi` | `API版本+MC版本` |
| Fabric Loom / Gradle 插件 | `gradleplugin` | `skip`（Rust 策略为 `GradlePlugin`） |
| Yarn / Quilt Mappings | `yarn` / `quiltmappings` | `MC版本+build.N`，构建号按 MC 版本分别递增 |

## 自定义策略

`prefix` 和 `suffix` 按字面匹配。省略 `pattern` 时，用目标 MC 版本做前缀或后缀。`regex` 必须传入非空合法表达式；要匹配整个版本，请自行加上 `^` 和 `$`。

三种策略都支持 `{mc}`。在 `regex` 中，库只转义替换进去的 MC 版本，不改表达式的其他部分。
