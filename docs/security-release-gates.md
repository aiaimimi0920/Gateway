# Security release gates & scan reporting policy

## 1. Scope & Shared Reusable Gate

`.github/workflows/security.yml` is the shared dependency and secret-scan gate for:

- `build-windows.yml`: immutable Windows candidates;
- `docker.yml`: verified container images and optional GHCR publication;
- `ghcr-stable-latest.yml`: promotes a verified image digest only when the
  highest published stable GitHub Release and its exact tag build are green;
- `release-tag.yml`: tagged Windows and Docker deployment bundles.

CodeQL remains a separate source-analysis workflow. Each language queues
independently, so a long Rust analysis does not delay a newer Actions or
JavaScript/TypeScript upload. Reviewed regular source-only changes select
Rust and/or JavaScript/TypeScript; reviewed documentation can select none.
Unknown changes, build and dependency inputs, workflow changes, a failed diff,
scheduled runs and manual runs analyze all three languages. An omitted language
is not a successful analysis. The query suite remains `security-extended`.

Redacted console route documents keep discovery fingerprints private. On edits,
the Gateway restores unchanged discovery evidence only for the same provider and
account; submitting new evidence with a binding requires a Secret Grant.
New discovery receipts use randomly salted Argon2id verification bound to the
address. Verification occurs during configuration compilation, not inference.
Old receipts remain readable and are replaced on the next successful discovery;
older Gateway builds cannot read the new receipt format.
Secret descriptors expose an opaque, process-keyed comparison for draft rebasing,
not a plain digest. A process restart or a different replica can require a reload
before rebasing; it cannot silently assume a secret remained unchanged.

---

## 2. Immutable Source Revision Handoff

Publication callers supply the event commit. The policy job exports it as
`source_sha`; OSV reads locks at that commit, and Gitleaks scans its history
without loading the scanner script from the scanned revision. Publication
requires a successful reusable workflow with `release_ready == 'true'`.
Windows candidate and tagged release builds verify that the scanned commit
equals the event commit before checkout.

For a manual tagged release, select the `Vx.y.z` tag as the workflow ref,
not a branch plus a separate tag input. Tagged releases check that the event
commit is on `main`'s history before scanning or checking out candidate code.
The publisher resolves the tag again and refuses to publish if it no longer
points to the scanned commit.

The explicit `rehearsal=true` dispatch runs the strict build and packaging
chain, verifies the Windows and Docker bundle checksums, and does not enter the
publisher job. It accepts `main` or the designated validation branch, does not
create a tag, and cannot create or modify a GitHub Release.

The Windows candidate upload preserves the already verified package tree,
including both `.env.example` templates. Before enabling hidden files for
that directory alone, it rejects reparse points and dotfiles other than the
reviewed templates and metadata shipped by the locked worker dependency.
The downloaded artifact must still match its packaged `checksums.sha256`.

Caller security jobs grant only `actions: read`, `contents: read`, `pull-requests: read`, and `security-events: write`; they never inherit publishing credentials. Separate concurrency groups prevent standalone, Windows, and Docker security runs from cancelling each other.

---

## 3. Advisory Development Reports vs Strict Publication Gates

| Mode | Where Used | Behavior |
| --- | --- | --- |
| **Advisory reporting** | Standalone dev security runs, `build-windows.yml` PRs / `scan_only: true` dispatches, and `docker.yml` PR image/stack verification | Runs complete OSV, Gitleaks, and `npm audit` checks, validates report schemas, and uploads redacted SARIF/JSON artifacts; valid vulnerability findings are reported without failing functional PR CI, whereas scanner execution/parse/upload errors still fail the job |
| **Strict enforcement** | Explicit Windows build dispatches (`scan_only=false`), `docker.yml` non-PR builds/publishes (including `main` pushes), and `release-tag.yml` (`Vx.y.z`) | Requires complete validated reports and `release_ready == 'true'` (zero unreviewed findings) before any candidate upload, GHCR push, or GitHub Release publication |

Review decisions affect release gating only. The original totals, including
reviewed findings, stay in the artifacts and standalone OSV SARIF.
`status.json` distinguishes `findings_free`, `reviewed_findings`,
`blocking_findings`, and `release_ready`; a scanner or report validation error
still blocks release. Do not ignore a whole scanner rule, file or directory.

**Scanner integrity rules**:
- **OSV Scanner (`2.5.1`, SHA-256 verified)**: Scans the committed Cargo and npm locks listed in `scripts/security-scan.mjs` and validates that its JSON and SARIF reports agree. The Rust AI Studio runtime is covered by the root Cargo lock; its prebuilt SpiderMonkey archives use [separate integrity checks](devtest-build.md#ai-studio-静态库依赖), not an OSV scan. `crates/gateway-sqlx/Cargo.toml` is an internal path dependency covered by the root lock.
- **OSV dashboard owner**: Standalone `security.yml` publishes the OSV analysis
  for its event commit to GitHub Code Scanning. Build and release workflows
  still scan the exact candidate, preserve validated artifacts, and fail
  strict gates on findings. They do not upload duplicate Code Scanning analyses:
  GitHub otherwise labels an expected release refusal as a scanner error.
- **Gitleaks (`8.24.3`, SHA-256 verified)**: Uses `--exit-code=2` for findings vs `1` for scanner errors; uploaded SARIF retains rule, commit, and file location while redacting secret snippets and author metadata.
- **Historical reviewed matches**: `scripts/security-reviewed-history.json`
  records each disposition by full commit, exact file, rule, line and finding
  count. Only proven synthetic or public data and owner-confirmed invalid values
  belong here. New commits or different matches still block release.
- **Desktop GTK**: Tauri 2.13 resolves GTK bindings to the newer `glib` line and removes `proc-macro-error` from the desktop lock. Keep these dependencies under the same complete, unsuppressed scan.
- **Desktop `chrono` (`RUSTSEC-2026-0543`)**: The Tauri lock records it as
  an optional `serde_with` dependency, but the desktop build does not enable
  it. Verify with `cargo tree --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-features --target all -i chrono`.
  This informational unmaintained-package advisory has no patched version.
  The all-feature, all-target graph was rechecked after the `serde 1.0.230`
  and Windows dependency resolution update, and again for the `gateway-ui` 0.1.11
  and 0.1.12 version-only manifest and lock changes. Repeating the check with
  Tokio 1.54.2 and rustls 0.23.49 returned no active reverse dependency. The
  `gateway-ui` 0.1.14, 0.1.15 and 0.1.16 updates changed only the package version in
  the desktop manifest and lockfile; the same all-feature, all-target check
  found no active reverse dependency for any of these revisions.
  The release review is valid only for the exact advisory revision and reviewed
  Cargo inputs, until 2027-01-05 00:00 UTC. Changed inputs, advisory revisions
  or expired review re-block release. Keep full lockfile coverage; remove the
  decision when the upstream dependency is removed or replaced.

---

## 4. Python validation dependency remediation

Dependabot #43 ([GHSA-rr9w-vmjp-9cg9](https://github.com/advisories/GHSA-rr9w-vmjp-9cg9),
medium) affects Pillow through 13.0.0. As of 2026-12-23 UTC the advisory lists
no patched release. The Cargo/npm OSV gate above does **not** cover this pip pin.

- **Scope and containment:** `tests/python/requirements.txt` installs Pillow on
  validation runners. Its only direct caller, `tools/probe-dots-media.py`, draws
  locally generated digits with a fixed font and encodes JPEG/PNG. It does not
  evaluate `ImageMath` expressions or decode user images. Do not extend the
  probe to process external images or expressions. Keep Pillow out of the
  Gateway runtime and leave the alert open. If new use of the affected API is
  needed first, block that change until a patched version is available.
- **Fix owner and trigger:** CI maintainers should check the advisory before
  the next candidate and weekly until fixed. Once a patched distribution is
  available for the CI Python versions, update the exact pin and the matching
  expectation in `tests/python/test_gateway_standalone_ci.py` together. Do not
  install a moving Git branch or add a scanner exception.
- **Acceptance:** install the pinned requirements in clean Windows and Linux
  environments and run `python -m unittest discover -s tests/python -p test_gateway_standalone_ci.py`.
  On Windows with the probe's Arial Bold font, also run
  `python -m unittest discover -s tests/python -p "test_dots*py"` to verify both
  image formats and tool-result replay. Confirm Dependabot marks the
  default branch fixed. If the upgrade fails, keep the alert open and block
  new image-processing uses rather than removing the media checks.

## 5. Local Policy Contract Tests

```powershell
node --test scripts/tests/security-ci-policy.test.mjs scripts/tests/security-release-gates.test.mjs scripts/tests/security-release-triage.test.mjs scripts/tests/security-report.test.mjs
```

See also [CI validation](ci-validation.md) and [HTTP client proxy policy](http-client-proxy-policy.md).
