# Maven data and repository queries

## Parsing limits

`MavenMetadata` distinguishes artifact-level metadata (`kind: "artifact"`) from version-level Snapshot metadata (`kind: "snapshot"`). The former exposes `versions`, `latest`, and `release`; the latter exposes `snapshot` and `snapshotVersions`. Nijika does not infer missing fields. In Rust, `versions()` returns an empty slice for Snapshot metadata.

POM parsing preserves expressions such as `${property}` and keeps `optional` as a string. `direct_dependencies()` returns only the dependencies declared in the current POM. Nijika does not build an effective POM, inherit parent POMs, apply dependency management, import BOMs, resolve transitive dependencies, mediate conflicts, or resolve version ranges. `getPom` does not look up timestamped Snapshot POMs automatically.

`stable` describes a recognized release format, not release quality or Minecraft compatibility. Prereleases, unknown formats, and versions with build metadata are not automatically marked stable.

## Repositories and results

Repository URLs must use HTTP(S) and cannot contain credentials, a query string, or a fragment. Browser requests omit credentials and reject redirects. Error messages do not include request URLs.

Queries schedule repositories in descending priority, then ascending repository ID. They deduplicate identical version strings, retain every source repository, and sort the result in ascending Maven order.

A repository response with the wrong metadata kind or a conflicting declared coordinate is reported as an XML error. The client handles non-2xx statuses without waiting for the error body.

A version query can return a result even if every repository fails. Check `errors` for individual failures and `successfulRepositories` to distinguish an empty successful query from a total failure. Invalid arguments and an explicitly selected missing or disabled repository fail the call itself.

## Timeouts and retries

| Query option | Default | Accepted range |
| --- | --- | --- |
| `timeoutMs` | 15000 | 1–120000 |
| `retries` | 2 | 0–5 |
| `concurrency` | 4 | 1–64 |

The timeout covers one attempt, including its response body. It does not include retry delays or time spent querying other repositories. The concurrency limit applies to each query separately.

Only network errors, timeouts, and HTTP 408, 429, or 5xx responses are retried. The delay starts at 200 ms and doubles after each retry. The client does not retry configuration or XML errors.

## Caching and CORS

Nijika does not cache or persist query results, or combine concurrent requests. Browsers still apply HTTP caching rules such as `Cache-Control` and `ETag`. The native Reqwest transport does not cache responses.

WASM cannot bypass browser CORS, and Nijika does not provide a public proxy. A `network` error can also come from DNS, TLS, or an offline connection; check the browser's Network panel before assuming CORS is the cause.
