# Security release gates & scan reporting policy

## 1. Scope & Shared Reusable Gate

`.github/workflows/security.yml` is the shared dependency and secret-scan gate for:

- `build-windows.yml`: immutable Windows candidates;
- `docker.yml`: verified container images and optional GHCR publication;
- `release-tag.yml`: tagged Windows and Docker deployment bundles.

CodeQL remains a separate source-analysis workflow.

---

## 2. Immutable Source Revision Handoff

The caller supplies the event commit (or the requested tag for a manual tag release). The policy job resolves that ref once and exports `source_sha`. OSV and Gitleaks check out the resolved commit. Only a successful reusable workflow with `findings_free == 'true'` permits the caller's build/publish job to run, and that job checks out the exact same `source_sha`. Moving a branch or tag during scanning cannot silently change the published payload.

Caller security jobs grant only `actions: read`, `contents: read`, `pull-requests: read`, and `security-events: write`; they never inherit publishing credentials. Separate concurrency groups prevent standalone, Windows, and Docker security runs from cancelling each other.

---

## 3. Advisory Development Reports vs Strict Publication Gates

| Mode | Where Used | Behavior |
| --- | --- | --- |
| **Advisory reporting** | Standalone dev security runs, `build-windows.yml` PRs / `scan_only: true` dispatches, and `docker.yml` PR image/stack verification | Runs complete OSV, Gitleaks, and `npm audit` checks, validates report schemas, and uploads redacted SARIF/JSON artifacts; valid vulnerability findings are reported without failing functional PR CI, whereas scanner execution/parse/upload errors still fail the job |
| **Strict enforcement** | `main` pushes (`scan_only: false`), `docker.yml` non-PR builds/publishes, and `release-tag.yml` (`Vx.y.z`) | Requires complete validated reports **and** `findings_free == 'true'` before any candidate upload, GHCR push, or GitHub Release publication |

**Scanner integrity rules**:
- **OSV Scanner (`2.5.1`, SHA-256 verified)**: Scans all five committed lockfiles (`Cargo.lock`, `crates/gateway-local-data/Cargo.lock`, `apps/desktop/src-tauri/Cargo.lock`, `apps/desktop/package-lock.json`, `scripts/package-lock.json`) in both JSON and SARIF modes and reconciles them against database drift. Note: `crates/gateway-sqlx/Cargo.toml` is an internal path dependency governed by root `Cargo.lock` (guarded by `tests/python/test_gateway_sqlx_dependency_contract.py`).
- **Gitleaks (`8.24.3`, SHA-256 verified)**: Uses `--exit-code=2` for findings vs `1` for scanner errors; uploaded SARIF retains rule, commit, and file location while redacting secret snippets and author metadata.
- **Known tracked advisories**: Desktop GTK transitive crates (`glib 0.18.5` / `RUSTSEC-2024-0429`, `proc-macro-error 1.0.4` / `RUSTSEC-2024-0370`) remain visible in complete reports without silent baseline suppression until upstream Tauri/GTK migration closes them.

---

## 4. Local Policy Contract Tests

```powershell
node --test scripts/tests/security-ci-policy.test.mjs scripts/tests/security-release-gates.test.mjs
```

See also [CI validation](ci-validation.md) and [HTTP client proxy policy](http-client-proxy-policy.md).
