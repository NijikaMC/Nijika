import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { once } from "node:events";
import { afterAll, beforeAll, expect, test } from "vitest";
import {
  MavenClient, compareMavenVersions, filterMavenVersions, filterMinecraftVersions,
  parseMavenMetadata, parseMavenPom, sortMavenVersions,
  type MavenMetadata, type MavenPom, type MavenQueryResult, type NijikaError,
} from "../pkg/nijika_wasm.js";

const metadataXml = await readFile(new URL("fixtures/repository.xml", import.meta.url), "utf8");
const snapshotXml = await readFile(new URL("fixtures/snapshot.xml", import.meta.url), "utf8");
const pomXml = await readFile(new URL("fixtures/pom.xml", import.meta.url), "utf8");
const counts = new Map<string, number>();
let concurrent = 0;
let peakConcurrent = 0;
let origin = "";
// These real HTTP integration routes exercise Fetch/AbortController deadlines and
// resolver concurrency against the platform clock; fake JS timers cannot drive socket I/O.
const server = createServer((request, response) => {
  const path = request.url ?? "/";
  counts.set(path, (counts.get(path) ?? 0) + 1);
  const repository = path.split("/")[1] ?? "";
  response.setHeader("Content-Type", "application/xml");
  if (repository === "missing") { response.writeHead(404).end("not found"); return; }
  // Leave error bodies pending: the client should classify and retry from headers.
  if (repository === "missing-slow") { response.writeHead(404).flushHeaders(); return; }
  if (repository === "flaky" && (counts.get(path) ?? 0) < 3) { response.writeHead(503).flushHeaders(); return; }
  if (repository === "wrong-metadata") { response.end(snapshotXml); return; }
  if (repository === "redirect") { response.writeHead(302, { Location: `${origin}/private/maven-metadata.xml` }).end(); return; }
  if (repository === "disconnect") { request.socket.destroy(); return; }
  if (repository === "slow-headers") { setTimeout(() => response.end(metadataXml), 150); return; }
  if (repository === "slow-body") {
    response.writeHead(200);
    response.write(metadataXml.slice(0, 10));
    setTimeout(() => response.end(metadataXml.slice(10)), 150);
    return;
  }
  if (repository.startsWith("concurrent-")) {
    concurrent += 1;
    peakConcurrent = Math.max(peakConcurrent, concurrent);
    setTimeout(() => { concurrent -= 1; response.end(metadataXml); }, 30);
    return;
  }
  response.end(path.endsWith(".pom") ? pomXml : path.includes("1.0-SNAPSHOT/") ? snapshotXml : metadataXml);
});

beforeAll(async () => {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("expected a TCP server address");
  origin = `http://127.0.0.1:${address.port}`;
});
afterAll(async () => {
  server.closeAllConnections();
  const { promise, resolve, reject } = Promise.withResolvers<void>();
  server.close(error => error ? reject(error) : resolve());
  await promise;
});

function clientFor(...ids: string[]): MavenClient {
  const client = new MavenClient();
  client.setOptions({ timeoutMs: 2_000, retries: 0, concurrency: 2 });
  for (const id of ids) client.addRepository({ id, url: `${origin}/${id}/` });
  return client;
}
function nijikaError(code: NijikaError["code"]) {
  return expect.objectContaining({
    constructor: Error,
    name: "NijikaError",
    code,
    details: expect.objectContaining({ code }),
    message: expect.not.stringContaining(origin),
  });
}
const listingPath = (id: string) => `/${id}/org/example/demo/maven-metadata.xml`;

test("exports parse fixture metadata and every nested raw POM shape as plain objects", () => {
  const artifact: MavenMetadata = parseMavenMetadata(metadataXml);
  expect(artifact.kind).toBe("artifact");
  expect(artifact.groupId).toBe("org.example");
  if (artifact.kind !== "artifact") throw new Error("expected artifact metadata");
  expect(artifact.versions).toStrictEqual(["1.0", "1.0", "2.0-rc1", "2.0"]);
  expect(artifact.latest).toBe(null);
  expect(artifact.release).toBe(null);
  const snapshot = parseMavenMetadata(snapshotXml);
  expect(snapshot.kind).toBe("snapshot");
  if (snapshot.kind !== "snapshot") throw new Error("expected snapshot metadata");
  expect(snapshot.snapshot).toStrictEqual({ timestamp: "20260101.123456", buildNumber: 7, localCopy: false });
  expect(snapshot.snapshotVersions).toStrictEqual([{ extension: "jar", classifier: "sources", value: "1.0-20260101.123456-7", updated: "20260101123456" }]);
  const pom: MavenPom = parseMavenPom(pomXml);
  expect(pom.groupId, "raw parsing must not inherit the parent group").toBe(null);
  expect(pom.version).toBe("${revision}");
  expect(pom.parent?.relativePath).toBe("");
  expect(pom.properties).toStrictEqual({ revision: "1.0", flag: "true" });
  expect(pom.properties).not.toBeInstanceOf(Map);
  expect(pom.dependencies[0]).toStrictEqual({
    groupId: "org.dep", artifactId: "library", version: "${revision}", scope: "runtime", optional: "${flag}",
    type: "jar", classifier: "client", exclusions: [{ groupId: "org.exclude", artifactId: "excluded" }],
  });
  expect(pom.dependencyManagement[0]?.type).toBe("pom");
  expect(pom.repositories[0]?.releases?.enabled).toBe("${flag}");
  expect(pom.repositories[0]?.releases?.checksumPolicy).toBe("fail");
  expect(pom.developers[0]?.properties).toStrictEqual({ team: "nijika" });
  expect(pom.developers[0]?.roles).toStrictEqual(["developer"]);
  expect(pom.licenses[0]?.distribution).toBe("repo");
  expect(pom.scm?.developerConnection).toBe("scm:git:ssh://example.org/nijika.git");
  expect(() => parseMavenMetadata("<metadata>")).toThrowError(nijikaError("xml"));
  expect(() => parseMavenPom("<metadata/>")).toThrowError(nijikaError("xml"));
});

test("version exports and Minecraft compatibility filtering delegate to Rust", () => {
  expect(compareMavenVersions("1-rc1", "1")).toBe(-1);
  expect(compareMavenVersions("1-final", "1")).toBe(0);
  expect(compareMavenVersions("2", "1")).toBe(1);
  expect(compareMavenVersions("0-2", "1")).toBe(-1);
  expect(compareMavenVersions("0-2", "2")).toBe(-1);
  const input = ["2", "1", "0-2", "1-beta"];
  expect(sortMavenVersions(input)).toStrictEqual(["0-2", "1-beta", "1", "2"]);
  expect(input).toStrictEqual(["2", "1", "0-2", "1-beta"]);
  expect(filterMavenVersions(input, { minimum: "1" })).toStrictEqual(["2", "1"]);
  expect(filterMavenVersions(input, { stableOnly: true, minimum: "1", maximum: "1", prefix: "1" })).toStrictEqual(["1"]);
  const unusual = ["1-sp", "1-0.alpha.1", "1"];
  expect(sortMavenVersions(unusual)).toStrictEqual(["1-0.alpha.1", "1", "1-sp"]);
  expect(filterMavenVersions(unusual, { maximum: "1" })).toStrictEqual(["1-0.alpha.1", "1"]);
  expect(filterMinecraftVersions(["21.1.5", "21.0.1", "custom"], "1.21.1", "neoforge")).toStrictEqual([
    { version: "21.1.5", compatibility: "compatible" },
    { version: "21.0.1", compatibility: "incompatible" },
    { version: "custom", compatibility: "unknown" },
  ]);
  expect(filterMinecraftVersions(
    ["26.1.0.10-beta", "26.1.2.79", "26.1.0.0-alpha.1+snapshot-1", "26.1.0"],
    "26.1",
    "neoforge",
  )).toStrictEqual([
    { version: "26.1.0.10-beta", compatibility: "compatible" },
    { version: "26.1.2.79", compatibility: "incompatible" },
    { version: "26.1.0.0-alpha.1+snapshot-1", compatibility: "incompatible" },
    { version: "26.1.0", compatibility: "unknown" },
  ]);
  expect(filterMinecraftVersions(["26.1.2.79"], "26.1.2", "neoforge")).toStrictEqual([
    { version: "26.1.2.79", compatibility: "compatible" },
  ]);
  expect(filterMinecraftVersions(
    ["1.21.1+build.1", "1.21.10+build.1", "1.21.1+build.x"],
    "1.21.1",
    "quiltmappings",
  )).toStrictEqual([
    { version: "1.21.1+build.1", compatibility: "compatible" },
    { version: "1.21.10+build.1", compatibility: "incompatible" },
    { version: "1.21.1+build.x", compatibility: "unknown" },
  ]);
  expect(filterMinecraftVersions(["1x21x1-build", "1.21.1-build"], "1.21.1", "regex", "^{mc}-")).toStrictEqual([
    { version: "1x21x1-build", compatibility: "incompatible" }, { version: "1.21.1-build", compatibility: "compatible" },
  ]);
  expect(() => filterMinecraftVersions([], "1.21.1", "regex")).toThrowError(nijikaError("invalidConfig"));
});

test("an empty expanded regex rejects both filtering and configured queries", async () => {
  expect(() => filterMinecraftVersions(["1.20.1", "1.21.1", "unknown"], "", "regex", "{mc}"))
    .toThrowError(nijikaError("invalidConfig"));

  const client = MavenClient.fromConfig({
    repositories: [{ id: "regex", url: `${origin}/regex/` }],
    dependencies: [
      { id: "demo", group: "org.example", artifact: "demo", repository: "regex", strategy: "regex", pattern: "{mc}" },
    ],
  });
  try {
    await expect(client.queryDependency("demo", "")).rejects.toEqual(nijikaError("invalidConfig"));
    const result = await client.queryDependency("demo", "1.0");
    expect(result.matches).toStrictEqual([
      { version: "1.0", compatibility: "compatible" },
      { version: "2.0-rc1", compatibility: "incompatible" },
      { version: "2.0", compatibility: "incompatible" },
    ]);
  } finally { client.free(); }
});

test("compatibility opt-out marks loader, Gradle plugin and unclassified versions as skip", () => {
  for (const strategy of ["fabricloader", "gradleplugin", "none"] as const) {
    expect(filterMinecraftVersions(["0.16.0", "1.21.1+build.1"], "", strategy)).toStrictEqual([
      { version: "0.16.0", compatibility: "skip" },
      { version: "1.21.1+build.1", compatibility: "skip" },
    ]);
  }
});

test("legacy NeoForge accepts prefixed and bare versions only for Minecraft 1.20.1", () => {
  expect(filterMinecraftVersions(
    ["1.20.1-47.1.79", "47.1.82", "48.1.0", "21.1.72", "custom"],
    "1.20.1",
    "legacyneoforge",
  )).toStrictEqual([
    { version: "1.20.1-47.1.79", compatibility: "compatible" },
    { version: "47.1.82", compatibility: "compatible" },
    { version: "48.1.0", compatibility: "unknown" },
    { version: "21.1.72", compatibility: "unknown" },
    { version: "custom", compatibility: "unknown" },
  ]);
  expect(filterMinecraftVersions(["1.20.1-47.1.79", "47.1.82"], "1.20.2", "legacyneoforge")).toStrictEqual([
    { version: "1.20.1-47.1.79", compatibility: "incompatible" },
    { version: "47.1.82", compatibility: "incompatible" },
  ]);
  expect(filterMinecraftVersions(["1.20.1-47.1.79", "47.1.82"], "1.20.1", "neoforge")).toStrictEqual([
    { version: "1.20.1-47.1.79", compatibility: "unknown" },
    { version: "47.1.82", compatibility: "unknown" },
  ]);
});

test("real Fetch aggregates partial success and retains exact provenance", async () => {
  const client = clientFor("b", "a", "missing", "wrong-metadata");
  try {
    const result: MavenQueryResult = await client.getVersions("org.example", "demo");
    expect(result.coordinate).toStrictEqual({ groupId: "org.example", artifactId: "demo", version: null });
    expect(result.successfulRepositories).toStrictEqual(["a", "b"]);
    expect(result.versions).toStrictEqual([
      { version: "1.0", repositories: ["a", "b"], stable: true },
      { version: "2.0-rc1", repositories: ["a", "b"], stable: false },
      { version: "2.0", repositories: ["a", "b"], stable: true },
    ]);
    expect(result.errors).toStrictEqual([
      { repository: "missing", error: { code: "http", status: 404 } },
      { repository: "wrong-metadata", error: { code: "xml", message: expect.any(String) } },
    ]);
    expect((await client.getVersions("org.example", "demo", "b")).successfulRepositories).toStrictEqual(["b"]);
    const allFailed = await client.getVersions("org.example", "demo", "missing");
    expect(allFailed.versions).toStrictEqual([]);
    expect(allFailed.successfulRepositories).toStrictEqual([]);
    expect(allFailed.errors[0]?.error.code).toBe("http");
    await expect(client.getVersions("../unsafe", "demo")).rejects.toEqual(nijikaError("invalidCoordinate"));
    await expect(client.getMetadata("org.example", "demo", "absent")).rejects.toEqual(nijikaError("repositoryNotFound"));
    await expect(client.getMetadata("org.example", "demo", "missing")).rejects.toMatchObject({
      constructor: Error,
      name: "NijikaError",
      code: "http",
      details: { code: "http", status: 404 },
      message: expect.not.stringContaining(origin),
    });
    const snapshot = await client.getMetadata("org.example", "demo", "a", "1.0-SNAPSHOT");
    expect(snapshot.kind).toBe("snapshot");
    const pom = await client.getPom("org.example", "demo", "1.0", "a");
    expect(pom.artifactId).toBe("demo");
  } finally { client.free(); }
});

test("options enforce bounded retries and do not retry permanent HTTP errors", async () => {
  const client = clientFor("flaky", "missing-slow");
  try {
    expect(() => client.setOptions({ timeoutMs: 0 })).toThrowError(nijikaError("invalidConfig"));
    expect(() => client.setOptions({ retries: 6 })).toThrowError(nijikaError("invalidConfig"));
    expect(() => client.setOptions({ concurrency: 0 })).toThrowError(nijikaError("invalidConfig"));
    client.setOptions({ timeoutMs: 2_000, retries: 2, concurrency: 1 });
    const result = await client.getVersions("org.example", "demo", "flaky");
    expect(result.errors.length).toBe(0);
    expect(counts.get(listingPath("flaky"))).toBe(3);
    const previous = counts.get(listingPath("missing-slow")) ?? 0;
    const missing = await client.getVersions("org.example", "demo", "missing-slow");
    expect(missing.errors).toStrictEqual([
      { repository: "missing-slow", error: { code: "http", status: 404 } },
    ]);
    expect(counts.get(listingPath("missing-slow"))).toBe(previous + 1);
  } finally { client.free(); }
});

test("Fetch deadlines cover headers and body, retries stay bounded, and failures redact URLs", async () => {
  for (const repository of ["slow-headers", "slow-body"]) {
    const client = clientFor(repository);
    try {
      client.setOptions({ timeoutMs: 25, retries: 1, concurrency: 1 });
      const previous = counts.get(listingPath(repository)) ?? 0;
      await expect(client.getMetadata("org.example", "demo", repository)).rejects.toEqual(nijikaError("timeout"));
      expect(counts.get(listingPath(repository))).toBe(previous + 2);
    } finally { client.free(); }
  }
  const client = clientFor("disconnect", "redirect");
  try {
    await expect(client.getMetadata("org.example", "demo", "disconnect")).rejects.toEqual(nijikaError("network"));
    await expect(client.getMetadata("org.example", "demo", "redirect")).rejects.toEqual(nijikaError("network"));
    expect(counts.get("/private/maven-metadata.xml"), "redirects must never be followed").toBe(undefined);
  } finally { client.free(); }
});

test("shared resolver limits real HTTP concurrency", async () => {
  peakConcurrent = 0;
  const client = clientFor("concurrent-a", "concurrent-b", "concurrent-c", "concurrent-d");
  try {
    const result = await client.getVersions("org.example", "demo");
    expect(result.successfulRepositories.length).toBe(4);
    expect(peakConcurrent).toBe(2);
  } finally { client.free(); }
});

test("async calls snapshot state and allow reentrant mutation inside Fetch", async () => {
  const client = clientFor("a");
  const originalFetch = globalThis.fetch;
  let reentered = false;
  globalThis.fetch = (input, init) => {
    if (!(input instanceof Request)) throw new Error("expected a Fetch Request");
    expect(input.credentials).toBe("omit");
    expect(input.redirect).toBe("error");
    expect(input.headers.get("authorization")).toBe(null);
    expect(input.headers.get("cookie")).toBe(null);
    if (!reentered) {
      reentered = true;
      client.setOptions({ timeoutMs: 1, retries: 0 });
      client.addRepository({ id: "reentrant", url: `${origin}/reentrant/` });
    }
    return originalFetch(input, init);
  };
  try {
    const pending = client.getVersions("org.example", "demo");
    client.addRepository({ id: "later", url: `${origin}/later/` });
    const result = await pending;
    expect(reentered).toBe(true);
    expect(result.successfulRepositories).toStrictEqual(["a"]);
    expect(result.errors.length).toBe(0);
    expect(counts.get(listingPath("later"))).toBe(undefined);
    expect(counts.get(listingPath("reentrant"))).toBe(undefined);
  } finally { globalThis.fetch = originalFetch; client.free(); }
  const freedClient = clientFor("a");
  const pending = freedClient.getVersions("org.example", "demo");
  freedClient.free();
  expect((await pending).successfulRepositories).toStrictEqual(["a"]);
});

test("compatibility opt-out preserves configured query versions and reentrant state", async () => {
  expect(() => MavenClient.fromConfig({ repositories: [{ id: "private", url: "https://user:secret@example.org/" }] })).toThrowError(expect.objectContaining({
    constructor: Error,
    name: "NijikaError",
    code: "invalidConfig",
    details: expect.objectContaining({ code: "invalidConfig" }),
    message: expect.not.stringMatching(/secret|https?:\/\//),
  }));
  expect(() => MavenClient.fromConfig({ dependencies: [{ id: "bad", group: "org.example", artifact: "demo", repository: "missing" }] })).toThrowError(nijikaError("invalidConfig"));
  const client = MavenClient.fromConfig({
    repositories: [{ id: "a", url: `${origin}/a/` }],
    dependencies: [
      { id: "loader", group: "org.example", artifact: "demo", repository: "a", strategy: "fabricloader" },
      { id: "plugin", group: "org.example", artifact: "demo", repository: "a", strategy: "gradleplugin" },
    ],
  });
  try {
    for (const id of ["loader", "plugin"]) {
      const result = await client.queryDependency(id, "");
      expect(result.result.successfulRepositories).toStrictEqual(["a"]);
      expect(result.result.versions).toStrictEqual([
        { version: "1.0", repositories: ["a"], stable: true },
        { version: "2.0-rc1", repositories: ["a"], stable: false },
        { version: "2.0", repositories: ["a"], stable: true },
      ]);
      expect(result.matches).toStrictEqual([
        { version: "1.0", compatibility: "skip" },
        { version: "2.0-rc1", compatibility: "skip" },
        { version: "2.0", compatibility: "skip" },
      ]);
    }
    await expect(client.queryDependency("absent", "1.21.1")).rejects.toEqual(nijikaError("invalidConfig"));
    const pending = client.queryDependency("loader", "1.21.1");
    client.addRepository({ id: "ignored", url: `${origin}/ignored/` });
    expect((await pending).result.successfulRepositories).toStrictEqual(["a"]);
  } finally { client.free(); }
});
