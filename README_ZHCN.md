# Nijika

[English](README.md)

> [!WARNING]
> 本仓库的代码、文档与测试主要由 AI 编码助手生成或在其协助下编写，可能包含错误、遗漏或未经验证的实现。请在使用前自行审查与测试；作者不对因使用本项目造成的任何损失负责。

Nijika 是一个用 Rust 写的 Maven 工具库，主要用于查询 Minecraft 模组开发依赖。它可以从多个仓库查询版本、解析 Metadata 和 POM、按 Maven 规则比较版本，并逐项标注 Minecraft 兼容性。浏览器也可以通过 WASM 调用。

POM 按原样读取，不生成 Effective POM，也不解析传递依赖。

[使用文档](docs/zh_cn/index.md)

## 许可证
本项目使用 [MIT](LICENSE)。
