# Rust 使用

`nijika-core` 默认通过 `native-http` 启用 Reqwest/Tokio。只做离线解析或使用自己的 `Transport` 时，可以关闭默认 feature。

## 快速开始

在仓库根目录运行下面的示例。`offline` 不访问网络，`query` 会请求远端仓库。

```sh
cargo run -p nijika-core --example offline
cargo run -p nijika-core --example query --features native-http
```

要在自己的项目里使用本地检出的 Nijika，请按实际位置调整 `path`：

```toml
[dependencies]
nijika-core = { path = "../Nijika/crates/nijika-core" }
# 只需离线解析时使用 default-features = false。
```

下面的例子不发请求：它生成 Metadata 路径，解析 XML，再按 Maven 规则排序和筛选版本。

```rust
use nijika_core::{MavenCoordinate, MavenMetadata, MavenPom};
use nijika_core::version::{sort_versions, filter_versions, VersionFilter};

fn main() -> nijika_core::Result<()> {
    let coordinate = MavenCoordinate::new("net.neoforged", "neoforge", None)?;
    assert_eq!(coordinate.metadata_path()?, "net/neoforged/neoforge/maven-metadata.xml");
    let metadata = MavenMetadata::parse(
        "<metadata><versioning><versions><version>1.0</version>\
         <version>1.0-rc1</version></versions></versioning></metadata>",
    )?;
    let mut versions = metadata.versions().to_vec();
    sort_versions(&mut versions); // 升序，Maven 风格而非 SemVer。
    let stable = filter_versions(&versions, &VersionFilter {
        stable_only: true,
        ..VersionFilter::default()
    });
    println!("{stable:?}");
    let pom = MavenPom::parse("<project><artifactId>demo</artifactId></project>")?;
    println!("{:?}", pom.direct_dependencies());
    Ok(())
}
```

如果要把解析和网络查询分开看，可以直接读 [`offline.rs`](../../crates/nijika-core/examples/offline.rs) 和 [`query.rs`](../../crates/nijika-core/examples/query.rs)。

## 常用 API

| Rust API | 语义 |
| --- | --- |
| `MavenCoordinate::new(group, artifact, Option<String>)` / `"g:a[:v]".parse()` | 校验坐标，拒绝路径穿越、控制字符、URL 转义和版本范围 |
| `MavenRepository::new(id, url)` | 创建仓库，默认启用、优先级 0，名称可选 |
| `Resolver::new(transport)` / `add_repository(repository)` | 指定 HTTP Transport、添加仓库。仓库 ID 不能重复 |
| `set_options(QueryOptions { timeout_ms, retries, concurrency })` | 设置单次请求超时、重试次数和每次查询的并发上限 |
| `get_versions(&coordinate, Option<&str>).await` | 坐标不可带版本；查询指定仓库或所有启用仓库 |
| `get_metadata(repository, &coordinate).await` | 坐标不带版本时读取制品级 Metadata，带版本时读取版本级 Metadata |
| `get_pom(repository, &coordinate).await` | 坐标必须带版本，返回原始 POM |
| `compare_versions(a, b)` / `sort_versions(&mut [String])` | Maven 风格比较与升序排序；等价版本按字面排序，相同项保持原顺序 |
| `filter_versions(&[String], &VersionFilter)` | 支持 `stable_only`、字面 `prefix`、含端点的 `minimum/maximum`，保留顺序 |
| `NijikaConfig::from_json(json)` / `validate()` | 校验仓库、依赖坐标、ID、仓库引用和 pattern |

解析范围、`stable` 和错误处理见 [Maven 数据与仓库查询](maven.md)；按 Minecraft 版本筛选前，先确认[兼容性状态和策略](minecraft.md)。
