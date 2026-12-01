/** Repository inputs reject credentials, query strings and fragments. Larger priorities run first. */
export interface MavenRepository {
  id: string;
  url: string;
  name?: string | null;
  enabled?: boolean;
  priority?: number;
}
export interface MavenCoordinate { groupId: string; artifactId: string; version: string | null }
export interface ArtifactMetadata {
  kind: "artifact";
  groupId: string | null;
  artifactId: string | null;
  latest: string | null;
  release: string | null;
  versions: string[];
  lastUpdated: string | null;
}
export interface SnapshotMetadata {
  kind: "snapshot";
  groupId: string | null;
  artifactId: string | null;
  version: string | null;
  lastUpdated: string | null;
  snapshot: MavenSnapshot | null;
  snapshotVersions: SnapshotVersion[];
}
export interface MavenSnapshot { timestamp: string | null; buildNumber: number | null; localCopy: boolean | null }
export interface SnapshotVersion { extension: string | null; classifier: string | null; value: string | null; updated: string | null }
export type MavenMetadata = ArtifactMetadata | SnapshotMetadata;
export interface PomParent { groupId: string | null; artifactId: string | null; version: string | null; relativePath: string | null }
export interface MavenDependency {
  groupId: string | null;
  artifactId: string | null;
  version: string | null;
  scope: string | null;
  /** Raw text: property expressions are not evaluated. */
  optional: string | null;
  type: string | null;
  classifier: string | null;
  exclusions: PomExclusion[];
}
export interface PomExclusion { groupId: string | null; artifactId: string | null }
export interface PomRepositoryPolicy { enabled: string | null; updatePolicy: string | null; checksumPolicy: string | null }
export interface PomRepository {
  id: string | null;
  name: string | null;
  url: string | null;
  layout: string | null;
  releases: PomRepositoryPolicy | null;
  snapshots: PomRepositoryPolicy | null;
}
export interface PomLicense { name: string | null; url: string | null; distribution: string | null; comments: string | null }
export interface PomDeveloper {
  id: string | null;
  name: string | null;
  email: string | null;
  url: string | null;
  organization: string | null;
  organizationUrl: string | null;
  roles: string[];
  timezone: string | null;
  properties: Record<string, string>;
}
export interface PomScm { connection: string | null; developerConnection: string | null; tag: string | null; url: string | null }
/** Raw POM only: no interpolation, inheritance, dependency-management application or BOM resolution. */
export interface MavenPom {
  modelVersion: string | null;
  groupId: string | null;
  artifactId: string | null;
  version: string | null;
  packaging: string | null;
  name: string | null;
  description: string | null;
  url: string | null;
  parent: PomParent | null;
  properties: Record<string, string>;
  dependencies: MavenDependency[];
  dependencyManagement: MavenDependency[];
  repositories: PomRepository[];
  licenses: PomLicense[];
  developers: PomDeveloper[];
  scm: PomScm | null;
}
export interface VersionFilter { stableOnly?: boolean; prefix?: string | null; minimum?: string | null; maximum?: string | null }
export type MinecraftVersionStrategy =
  | "forge" | "neoforge" | "legacyneoforge"
  | "fabricloader" | "fabricapi" | "yarn"
  | "quiltmappings" | "gradleplugin"
  | "prefix" | "suffix" | "regex" | "none";
export type MinecraftCompatibility = "compatible" | "incompatible" | "unknown" | "skip";
export interface MinecraftVersionMatch { version: string; compatibility: MinecraftCompatibility }
export interface MavenVersion { version: string; repositories: string[]; stable: boolean }
export type NijikaErrorDetails =
  | { code: "invalidCoordinate"; message: string }
  | { code: "invalidConfig"; message: string }
  | { code: "xml"; message: string }
  | { code: "http"; status: number }
  | { code: "network" }
  | { code: "timeout" }
  | { code: "repositoryNotFound"; id: string };
/** Thrown/rejected values are Error instances, not raw Fetch exceptions. */
export interface NijikaError extends Error { name: "NijikaError"; code: NijikaErrorDetails["code"]; details: NijikaErrorDetails }
export interface RepositoryError { repository: string; error: NijikaErrorDetails }
export interface MavenQueryResult {
  coordinate: MavenCoordinate;
  versions: MavenVersion[];
  errors: RepositoryError[];
  successfulRepositories: string[];
}
export interface QueryOptions { timeoutMs?: number; retries?: number; concurrency?: number }
export interface DependencyConfig {
  id: string;
  name?: string | null;
  group: string;
  artifact: string;
  repository: string;
  strategy?: MinecraftVersionStrategy;
  pattern?: string | null;
}
export interface NijikaConfig { repositories?: MavenRepository[]; dependencies?: DependencyConfig[] }
export interface ResolvedDependencyConfig {
  id: string;
  name: string | null;
  group: string;
  artifact: string;
  repository: string;
  strategy: MinecraftVersionStrategy;
  pattern: string | null;
}
/** Every result version is annotated; fabricloader/gradleplugin/none use compatibility "skip". */
export interface DependencyQueryResult { dependency: ResolvedDependencyConfig; result: MavenQueryResult; matches: MinecraftVersionMatch[] }
export function parseMavenMetadata(xml: string): MavenMetadata;
export function parseMavenPom(xml: string): MavenPom;
export function compareMavenVersions(a: string, b: string): -1 | 0 | 1;
/** Returns a new ascending array without mutating the input. */
export function sortMavenVersions(versions: readonly string[]): string[];
export function filterMavenVersions(versions: readonly string[], filter: VersionFilter): string[];
/** Preserves every input in order; fabricloader/gradleplugin/none mark each version "skip". */
export function filterMinecraftVersions(versions: readonly string[], minecraftVersion: string, strategy: MinecraftVersionStrategy, pattern?: string | null): MinecraftVersionMatch[];
export class MavenClient {
  constructor();
  free(): void;
  static fromConfig(config: NijikaConfig): MavenClient;
  addRepository(repository: MavenRepository): void;
  /** Each call replaces options; omitted properties take core defaults. */
  setOptions(options: QueryOptions): void;
  getVersions(group: string, artifact: string, repository?: string | null): Promise<MavenQueryResult>;
  getMetadata(group: string, artifact: string, repository: string, version?: string | null): Promise<MavenMetadata>;
  getPom(group: string, artifact: string, version: string, repository: string): Promise<MavenPom>;
  queryDependency(id: string, minecraftVersion: string): Promise<DependencyQueryResult>;
}
