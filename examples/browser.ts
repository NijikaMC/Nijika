import init, {
  MavenClient,
  type DependencyQueryResult,
  type NijikaConfig,
} from "../crates/nijika-wasm/pkg-web/nijika_wasm.js";

/** Invoke from a browser lifecycle hook (for example Vue onMounted), not SSR. */
export async function queryConfiguredDependency(
  config: NijikaConfig,
  dependencyId: string,
  minecraftVersion: string,
): Promise<DependencyQueryResult> {
  await init();
  const client = MavenClient.fromConfig(config);
  try {
    client.setOptions({ timeoutMs: 10_000, retries: 2, concurrency: 4 });
    return await client.queryDependency(dependencyId, minecraftVersion);
  } finally {
    client.free();
  }
}
