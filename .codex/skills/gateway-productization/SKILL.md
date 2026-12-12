---
name: gateway-productization
description: Prepare Gateway portable delivery, provider acceptance evidence, or runtime operations. Use for explicit productization or delivery work, not every code edit.
---

# Gateway Productization

## Boundaries and authoritative instructions

- Resolve the standalone checkout with `git rev-parse --show-toplevel`; preserve unrelated or uncommitted edits.
- Local package output is `../Release/Gateway` from that root unless CI explicitly supplies a staging root. Disposable scratch stays in `C:/Users/Public/nas_home/AI/GameEditor/linshi`; maintained scripts and fixtures belong in the repository.
- Do not remove, rotate, redact, variableize, or migrate owner-retained development secrets, or package live `.ng` data.
- Read root `AGENTS.md` for batching, subagent thresholds, cache ownership, validation commands, code-size gates and whole-card closure. Do not duplicate those rules here.

## Select the requested delivery work

1. Packaging: read `docs/devtest-build.md`; ordinary EXE/package requests use devtest, formal releases require explicit request. Verify package/path contract, dependency preflight and lifecycle; use isolated startup/runtime E2E where required.
2. Providers: read `docs/development-mode.md`, `docs/providers/roadmap.md` and the owning provider contract. Complete the authorized scenario and classify evidence honestly; live upstream calls require opt-in and are not default CI.
3. Runtime operations: read the owning protocol/security/deployment contract and `docs/local-data-storage.md`. Preserve credentials and storage compatibility; validate relevant observability, recovery and access boundaries without changing a running instance implicitly.

For affected line manifests use `python tools/validate-gateway-line-manifests.py`; for desktop TypeScript use `npm --prefix apps/desktop run typecheck`. Other focused commands and milestone gates are maintained in root `AGENTS.md`.

## Completion

Report package kind/path, passing focused checks and unexecuted package/live-upstream validation. Source inspection is not runtime acceptance. Never relabel devtest as release. Add long-form handoff receipts only when the active plan or user explicitly requests them.
