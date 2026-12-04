# Security release gates & scan reporting policy

## 1. Scope & Shared Reusable Gate

`.github/workflows/security.yml` is the shared dependency and secret-scan gate for:

- `build-windows.yml`: immutable Windows candidates;
- `docker.yml`: verified container images and optional GHCR publication;
- `release-tag.yml`: tagged Windows and Docker deployment bundles.

CodeQL remains a separate source-analysis workflow.

---

## 2. Immutable Source Revision Handoff

The caller supplies the event commit (or the requested tag for a manual tag release). The policy job resolves that ref once and exports `source_sha`. OSV reads locks at that commit; Gitleaks scans its history without loading the scanner script from the scanned revision. Only a successful reusable workflow with `findings_free == 'true'` permits publication. The Windows build also verifies that the resolved commit equals the event commit before checkout. Moving a branch or tag during scanning cannot silently change the published payload.

Caller security jobs grant only `actions: read`, `contents: read`, `pull-requests: read`, and `security-events: write`; they never inherit publishing credentials. Separate concurrency groups prevent standalone, Windows, and Docker security runs from cancelling each other.

---

## 3. Advisory Development Reports vs Strict Publication Gates

| Mode | Where Used | Behavior |
| --- | --- | --- |
| **Advisory reporting** | Standalone dev security runs, `build-windows.yml` PRs / `scan_only: true` dispatches, and `docker.yml` PR image/stack verification | Runs complete OSV, Gitleaks, and `npm audit` checks, validates report schemas, and uploads redacted SARIF/JSON artifacts; valid vulnerability findings are reported without failing functional PR CI, whereas scanner execution/parse/upload errors still fail the job |
| **Strict enforcement** | `main` pushes (`scan_only: false`), `docker.yml` non-PR builds/publishes, and `release-tag.yml` (`Vx.y.z`) | Requires complete validated reports **and** `findings_free == 'true'` before any candidate upload, GHCR push, or GitHub Release publication |

**Scanner integrity rules**:
- **OSV Scanner (`2.5.1`, SHA-256 verified)**: Scans committed Cargo and npm locks and the AI Studio proof's `go.mod`. It checks all Go module findings without requiring the native proof toolchain, and validates that its JSON and SARIF reports agree. `crates/gateway-sqlx/Cargo.toml` is an internal path dependency covered by the root lock.
- **Gitleaks (`8.24.3`, SHA-256 verified)**: Uses `--exit-code=2` for findings vs `1` for scanner errors; uploaded SARIF retains rule, commit, and file location while redacting secret snippets and author metadata.
- **Desktop GTK**: Tauri 2.13 resolves GTK bindings to the newer `glib` line and removes `proc-macro-error` from the desktop lock. Keep these dependencies under the same complete, unsuppressed scan.

---

## 4. Local Policy Contract Tests

```powershell
node --test scripts/tests/security-ci-policy.test.mjs scripts/tests/security-release-gates.test.mjs
```

See also [CI validation](ci-validation.md) and [HTTP client proxy policy](http-client-proxy-policy.md).
