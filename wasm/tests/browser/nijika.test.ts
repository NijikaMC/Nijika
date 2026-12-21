import { beforeAll, expect, test } from "vitest";
import init, {
  MavenClient,
  filterMavenVersions,
  filterMinecraftVersions,
  parseMavenMetadata,
  parseMavenPom,
  sortMavenVersions,
} from "../../../crates/nijika-wasm/pkg-web/nijika_wasm.js";
import metadataXml from "../fixtures/repository.xml?raw";
import snapshotXml from "../fixtures/snapshot.xml?raw";
import pomXml from "../fixtures/pom.xml?raw";

beforeAll(async () => {
  await init();
});

test("web WASM distinguishes artifact and snapshot metadata", () => {
  const metadata = parseMavenMetadata(metadataXml);
  expect(metadata.kind).toBe("artifact");
  if (metadata.kind !== "artifact") throw new Error("expected artifact metadata");
  expect(metadata.versions).toEqual(["1.0", "1.0", "2.0-rc1", "2.0"]);
  expect(metadata.latest).toBeNull();

  const snapshot = parseMavenMetadata(snapshotXml);
  expect(snapshot.kind).toBe("snapshot");
  if (snapshot.kind !== "snapshot") throw new Error("expected snapshot metadata");
  expect(snapshot.snapshot).toEqual({ timestamp: "20260101.123456", buildNumber: 7, localCopy: false });
  expect(snapshot.snapshotVersions[0]?.value).toBe("1.0-20260101.123456-7");
});

test("web WASM preserves raw POM expressions and JavaScript object properties", () => {
  const pom = parseMavenPom(pomXml);
  expect(pom.groupId).toBeNull();
  expect(pom.parent?.groupId).toBe("org.parent");
  expect(pom.version).toBe("${revision}");
  expect(pom.properties).toEqual({ revision: "1.0", flag: "true" });
  expect(pom.properties).not.toBeInstanceOf(Map);
  expect(pom.dependencies[0]).toMatchObject({ artifactId: "library", version: "${revision}", optional: "${flag}" });
});

test("web WASM orders Maven qualifiers and filters stable versions", () => {
  const versions = ["1.0.1", "1.0", "1.0-rc1"];
  expect(sortMavenVersions(versions)).toEqual(["1.0-rc1", "1.0", "1.0.1"]);
  expect(versions).toEqual(["1.0.1", "1.0", "1.0-rc1"]);
  expect(filterMavenVersions(versions, { stableOnly: true, maximum: "1.0" })).toEqual(["1.0"]);
});

test("web WASM keeps unknown loader compatibility distinct from incompatibility", () => {
  expect(filterMinecraftVersions(["21.1.2", "21.2.1", "custom"], "1.21.1", "neoforge")).toEqual([
    { version: "21.1.2", compatibility: "compatible" },
    { version: "21.2.1", compatibility: "incompatible" },
    { version: "custom", compatibility: "unknown" },
  ]);
  expect(filterMinecraftVersions(["26.1.0.10-beta", "26.1.2.79"], "26.1", "neoforge")).toEqual([
    { version: "26.1.0.10-beta", compatibility: "compatible" },
    { version: "26.1.2.79", compatibility: "incompatible" },
  ]);
  expect(filterMinecraftVersions(["26.1.2.79"], "26.1.2", "neoforge")).toEqual([
    { version: "26.1.2.79", compatibility: "compatible" },
  ]);
  expect(filterMinecraftVersions(
    ["1.21.1+build.1", "1.21.10+build.1", "1.21.1+build.x"],
    "1.21.1",
    "quiltmappings",
  )).toEqual([
    { version: "1.21.1+build.1", compatibility: "compatible" },
    { version: "1.21.10+build.1", compatibility: "incompatible" },
    { version: "1.21.1+build.x", compatibility: "unknown" },
  ]);
});

test("web WASM compatibility opt-out preserves loader and plugin query versions", async () => {
  const client = MavenClient.fromConfig({
    repositories: [{ id: "fixture", url: new URL("/__nijika_fixtures__/", window.location.href).href }],
    dependencies: [
      { id: "loader", group: "org.example", artifact: "demo", repository: "fixture", strategy: "fabricloader" },
      { id: "plugin", group: "org.example", artifact: "demo", repository: "fixture", strategy: "gradleplugin" },
    ],
  });
  try {
    for (const [id, strategy] of [["loader", "fabricloader"], ["plugin", "gradleplugin"]] as const) {
      expect(filterMinecraftVersions(["0.16.0", "1.21.1+build.1"], "", strategy)).toEqual([
        { version: "0.16.0", compatibility: "skip" },
        { version: "1.21.1+build.1", compatibility: "skip" },
      ]);
      const result = await client.queryDependency(id, "");
      expect(result.result.errors).toEqual([]);
      expect(result.result.versions).toEqual([
        { version: "1.0", repositories: ["fixture"], stable: true },
        { version: "2.0-rc1", repositories: ["fixture"], stable: false },
        { version: "2.0", repositories: ["fixture"], stable: true },
      ]);
      expect(result.matches).toEqual([
        { version: "1.0", compatibility: "skip" },
        { version: "2.0-rc1", compatibility: "skip" },
        { version: "2.0", compatibility: "skip" },
      ]);
    }
  } finally {
    client.free();
  }
});

test("web WASM legacy NeoForge accepts bare 47.x without changing modern NeoForge", () => {
  expect(filterMinecraftVersions(["1.20.1-47.1.79", "47.1.82", "21.1.72"], "1.20.1", "legacyneoforge")).toEqual([
    { version: "1.20.1-47.1.79", compatibility: "compatible" },
    { version: "47.1.82", compatibility: "compatible" },
    { version: "21.1.72", compatibility: "unknown" },
  ]);
  expect(filterMinecraftVersions(["1.20.1-47.1.79", "47.1.82"], "1.20.2", "legacyneoforge")).toEqual([
    { version: "1.20.1-47.1.79", compatibility: "incompatible" },
    { version: "47.1.82", compatibility: "incompatible" },
  ]);
  expect(filterMinecraftVersions(["1.20.1-47.1.79", "47.1.82"], "1.20.1", "neoforge")).toEqual([
    { version: "1.20.1-47.1.79", compatibility: "unknown" },
    { version: "47.1.82", compatibility: "unknown" },
  ]);
});

test("browser Fetch queries local Maven metadata and preserves provenance", async () => {
  const client = new MavenClient();
  try {
    client.addRepository({ id: "fixture", url: new URL("/__nijika_fixtures__/", window.location.href).href });
    client.setOptions({ timeoutMs: 2000, retries: 0, concurrency: 1 });
    const result = await client.getVersions("org.example", "demo");
    expect(result.errors).toEqual([]);
    expect(result.successfulRepositories).toEqual(["fixture"]);
    expect(result.versions).toEqual([
      { version: "1.0", repositories: ["fixture"], stable: true },
      { version: "2.0-rc1", repositories: ["fixture"], stable: false },
      { version: "2.0", repositories: ["fixture"], stable: true },
    ]);
  } finally {
    client.free();
  }
});
