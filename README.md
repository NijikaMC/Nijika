# Nijika

[简体中文](README_ZHCN.md)

> [!WARNING]
> Most of the code, documentation, and tests were written by or with AI coding assistants. They may contain errors, omissions, or unverified implementations. Review and test the project before relying on it. The author is not responsible for losses arising from its use.

Nijika is a Rust library for querying Maven repositories for Minecraft mod development. It reads Maven metadata and POM files, merges version lists from multiple repositories, compares versions using Maven rules, and reports whether a dependency version matches a target Minecraft version. The WASM build exposes these operations to JavaScript and TypeScript.

Nijika reads raw POMs. It does not build an effective POM or resolve transitive dependencies.

[Documentation](docs/index.md)

## License

Nijika is licensed under the [MIT License](LICENSE).
