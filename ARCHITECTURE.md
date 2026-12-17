# Neuro Gateway — Architecture Specification

## Overview

Neuro Gateway is an independently runnable AI gateway and multi-provider relay written in Rust, shipping both a headless service (`gateway`) and a local Windows desktop shell (`gateway-ui`).

Gateway is the authoritative runtime owner of:

- Public OpenAI-compatible and provider-native inference entrypoints (`/v1/*`, `/v1beta/*`, `/v2/chat`, `/model/:model/*`).
- Internal management and operator APIs (`/v1/internal/gateway/*`).
- Local and hosted access-key authentication, account-group authorization, and prepaid/cash balance enforcement.
- Provider line manifests (`manifests/`), route compilation, session sticky affinity, SmartRouting tiering, and EWMA latency tie-breaking.
- Three-adapter call preparation (`call_adapter` + `fingerprint_adapter` + `special_adapter`), same-protocol fast path, and canonical cross-protocol bridging.
- Request-level send budgets (`RequestBudget`), retry/wait budgets (`WaitBudget`), AIMD adaptive concurrency, circuit breakers, and egress fluctuation recovery.
- OAuth/session refresh scheduling, encrypted `NGBK` backup/restore, request audits, prompt-cache accounting, and local/remote browser-worker execution.

New feature scoping and provider channel acceptance follow [docs/development-mode.md](docs/development-mode.md) and [docs/providers/roadmap.md](docs/providers/roadmap.md).

---

## System Boundary & Deployment Modes

Gateway supports two storage and operating modes controlled by `GATEWAY_STORAGE_MODE`:

1. **Local Mode (`GATEWAY_STORAGE_MODE=local`)** — Default for personal workstations and `gateway-ui` desktop-managed backends:
   - Runs as a single standalone process (`GATEWAY_RUNTIME_ROLE=standalone`) with **zero external database or Redis dependencies**.
   - Persists configuration, sealed credentials, access keys, balances, and `request_audits` in embedded SQLite (`runtime.sqlite3`) and local object files under `.ng` (see [docs/local-data-storage.md](docs/local-data-storage.md)).
2. **Server Mode (`GATEWAY_STORAGE_MODE=server`)** — Used by Docker Compose and Neuro Platform deployments:
   - Uses **PostgreSQL** (`GATEWAY_DATABASE_URL` / `DATABASE_URL`) as the durable store for hosted credentials, access catalogs, audits, and operator workflows.
   - Uses **Redis / Valkey** (`GATEWAY_REDIS_URL`) for hot projections, distributed leases, rate-limit windows, and runtime caches.
   - Uses local or S3-compatible object storage for browser/session state bundles.

Platform, Loom, and Otter integrate strictly over Gateway HTTP contracts (see [INTEGRATION_CONTRACT.md](INTEGRATION_CONTRACT.md)); host-application business code is never embedded into this repository.

---

## Workspace Layout & Crate Responsibilities

| Path | Role |
| --- | --- |
| `src/` (`gateway` / `neuro_gateway`) | Core HTTP/WebSocket router, 5-stage pipeline, routing engine, protocol adapters, management console APIs, and background workers |
| `crates/gateway-core` | Foundational error types, rate-limiting, retry/wait primitives, and credential helpers |
| `crates/gateway-provider-kit` | Declarative provider specs (`DeclarativeProviderSpec`) and bounded SSE decoders (`BoundedSseDecoder`) |
| `crates/gateway-embedded-ui` | Embedded web management console assets (`management-ui` feature), decoupling UI asset edits from core Rust recompilation |
| `crates/gateway-local-data` | Shared `.ng` directory discovery, OS writer locks, startup migrations, and `NGBK` backup/restore |
| `crates/gateway-sqlx` | Unified SQLite / PostgreSQL database layer |
| `crates/cpa-http-transport`, `crates/cpa-claude-profile`, `crates/http2-go-compat` | Client TLS/HTTP2 fingerprint profiles and wire-fidelity transports |
| `crates/gateway-copilot-runtime` | Optional isolated process runtime ownership (`copilot-sdk-runtime`, disabled in default builds) |
| `apps/desktop/` | React + TypeScript management console (`@neuro/ui`) and Tauri Windows launcher (`gateway-ui`) |
| `manifests/` | Provider line manifests (`line-*.json`) and JSON schema |
| `scripts/` | Local Node/Playwright browser workers, effective-code-line scanner, and dev/test runners |
| `tests/` | Consolidated Rust integration suites (`tests/suite_*.rs`) and Python repository/packaging contract tests (`tests/python/`) |
| `tools/` | Devtest/release build & packaging scripts, manifest validators, and isolated verification harnesses |

---

## Tech Stack

| Component | Choice | Notes |
| --- | --- | --- |
| Language & Runtime | Rust (`edition = 2021`, `tokio`) | Predictable tail latency, memory safety, zero GC pauses |
| HTTP / WS Server | `axum 0.7` + `tower` | Streaming SSE, multipart, WebSocket, and per-route body limits ([REQUEST_BODY_LIMIT_DESIGN.md](REQUEST_BODY_LIMIT_DESIGN.md)) |
| Outbound HTTP | `wreq 0.16.1`, `reqwest 0.12.28`, `cpa-http-transport`, `tokio-rustls` | Chrome/native TLS profiles plus explicit Windows/env proxy policy ([docs/http-client-proxy-policy.md](docs/http-client-proxy-policy.md)) |
| Storage | `gateway-sqlx` (SQLite / PostgreSQL), `deadpool-redis`, `aws-sdk-s3` | Dual `local` / `server` persistence without runtime ORM overhead |
| Concurrency | `dashmap`, `parking_lot`, `arc-swap` | Lock-free hot reads, compiled route snapshot swaps, AIMD permits |

---

## 5-Stage Request Pipeline

Every public model/tool request traverses five sequential stages carried by `PipelineContext`:

```text
Stage 1: Auth      → Validate external Gateway API key / project key / user credential
Stage 2: Filter    → Content filter chain + local/hosted quota or cash pre-deduction
Stage 3: Route     → Resolve allowed candidates + sticky session affinity + SmartRouting & health filtering
Stage 4: Send      → Prepare 3-adapter call flow → execute within RequestBudget & WaitBudget (direct_http / browser_backed)
Stage 5: Finalize  → TrackedStream lifecycle + usage/prompt-cache/audit write-back + settle or refund
```

### Routing, Health, and Budgets

- **SmartRouting & Affinity** ([docs/smart-routing.md](docs/smart-routing.md)): Ranks eligible candidates by configurable `availability`, `intelligence`, and `price` tiers, preserves per-session account stickiness, and breaks equal-priority ties with bounded in-memory EWMA latency observations.
- **Request & Retry Budgets** ([docs/request-budget.md](docs/request-budget.md), [docs/retry-wait-policy.md](docs/retry-wait-policy.md)): `PipelineContext.request_budget` bounds total adapter attempts (default max 6; non-idempotent tool/media requests capped at 1 unless rejected pre-delivery) and overall deadline; `WaitBudget` honors upstream `retry-after-ms` / `Retry-After` headers within a bounded sleep cap.
- **Concurrency & Recovery** ([docs/gateway-network-recovery.md](docs/gateway-network-recovery.md), [docs/official-site-health.md](docs/official-site-health.md)): Per-provider `AimdController` governs in-flight permits; temporary model circuits, egress fluctuation probes, and 20 read-only official status-page adapters isolate upstream outages without corrupting credential state.

---

## Provider Integration Model

### 1. Three-Adapter Call Flow

Provider execution is composed by `protocol::call_flow::prepare` ([docs/provider-call-flow.md](docs/provider-call-flow.md)):

1. **`call_adapter`** (`auto`, `openai`, `anthropic`, `gemini`, `cohere`): Selects wire serialization format or same-protocol passthrough.
2. **`fingerprint_adapter`** (`auto`, `codex_cli`, `claude_cli`, `workbuddy`, `cpa`, `cpa_claude_code`, `antigravity`, `session`): Applies client header/body defaults and transport profile at the final send step ([docs/request-client-profiles.md](docs/request-client-profiles.md), [docs/codex-wire-fidelity.md](docs/codex-wire-fidelity.md)).
3. **`special_adapter`**: Binds product-specific multi-step or session-backed executors (`none` for standard APIs; dedicated owners for Cursor, Gemini Web/Canvas, AI Studio Web, SAP AI Core, Kiro, LumaLabs, Suno, Udio, Perplexity Web, FreeBuff, Accio, Basispoints, etc.).

### 2. Onboarding Tiers

- **Declarative / Preset Compatible** (preferred): Standard HTTPS + Bearer/Header/OAuth providers reuse `crates/gateway-provider-kit` (`DeclarativeProviderSpec`), `openai_compatible`, `anthropic_compatible`, or `search_api_compatible` without duplicating boilerplate across directories.
- **Protocol Hooks (`ProtocolHook`)**: Narrow field rewrites or header adjustments on top of an existing family.
- **Dedicated Protocol & Upstream Owners (`src/protocol/*`, `src/upstream/*`)**: Used only for non-OpenAI wire formats:
  - **Model & Cloud Native**: `gemini_api_compatible` (`google_gemini_api`, `google_vertex_gemini`, `vertex-express-api`), `bedrock_converse` (SigV4 / Bearer + AWS EventStream), `cohere_chat` (`/v2/chat`), `dashscope_compatible` (`dashscope_text` / `dashscope_multimodal`), `sap-aicore-chat` (Service Key client-secret / X.509, Azure OpenAI Chat, Native/Stored Responses, Orchestration v2, SAP Bedrock Converse), `cloudflare-workers-ai` (with UTC Neurons guard).
  - **Coding & OAuth Native**: `cursor_remote` (100% in-process Rust HTTP/2 + Connect/Protobuf + serial MCP tool continuation), `chatgpt` / Codex OAuth, `antigravity-oauth`, `kiro-oauth` / `kiro-api-key`, `grok-oauth`, `nous-portal-oauth`, `dim-user-oauth`, `quick-oauth`.
  - **Search & Fetch**: `search_api_compatible` (`you`, `exa`, `tavily`, `linkup`, `jina`, `perplexity-search`, `websearchapi`) under unified `/v1/search` and `/v1/fetch` routing ([docs/search-fetch-tools.md](docs/search-fetch-tools.md)).
  - **Media & Session-Backed Surfaces**: `lumalabs-api` / `lumalabs-mcp` / `lumalabs-web`, `aistudio-web`, `gemini-canvas`, `gemini-web`, `flowmusic-web`, `stitch-web`, `suno-web`, `udio-web`, `perplexity-web`, `grok-web`, `qwen-web`, `freebuff-web`, `accio`.

### 3. Streaming, Error Handling, and Observability

- **Streaming (`TrackedStream`)**: Wraps outbound streams, measures first-chunk TTFT, enforces completion/EOF framing before emitting terminal events, and guarantees AIMD/in-flight cleanup on `Drop` ([docs/latency-metrics.md](docs/latency-metrics.md)).
- **Structured Errors**: Upstream and extractor errors map to `GatewayError` (`ErrorKind` + `FallbackHint`), documented in [ERROR_HANDLING_STRATEGY.md](ERROR_HANDLING_STRATEGY.md).
- **Prompt-Cache Telemetry**: Captures Anthropic `cache_creation_input_tokens` / `cache_read_input_tokens` and OpenAI cached tokens into `request_audits`, `/metrics`, and summary endpoints ([PROMPT_CACHE_MONITORING_DESIGN.md](PROMPT_CACHE_MONITORING_DESIGN.md)).

---

## Public & Internal HTTP Surface

| Endpoint Group | Representative Paths | Owner / Notes |
| --- | --- | --- |
| Text & Coding | `POST /v1/chat/completions`, `/v1/responses`, `/v1/messages`, `/v1/messages/count_tokens`, `/v1/completions`, `GET /v1/models` | OpenAI / Anthropic compatible + native Claude token counting + Responses WebSocket |
| Native Model APIs | `GET /v1beta/models`, `GET /v1beta/models/{model}`, `POST /v1(beta)/models/*action`, `/model/:model/converse[-stream]`, `/v2/chat`, `/api/v1/services/aigc/*` | Gemini (`generateContent`, `streamGenerateContent`, `countTokens`, discovery), AWS Bedrock, Cohere v2, DashScope |
| Multimodal & Tools | `POST /v1/embeddings`, `/v1/images/*`, `/v1/audio/*`, `/v1/music/generations`, `/v1/videos/generations`, `/v1/search`, `/v1/fetch` | Explicit ingress & outbound modality families |
| Health & Metrics | `GET /healthz`, `/readyz`, `/metrics` | Liveness, dependency readiness, Prometheus histograms |
| Management & Console | `/v1/internal/gateway/**` | Protected by management key slots ([docs/management-key-slots.md](docs/management-key-slots.md)) and `x-secret-grant` |
| Browser Executor | `/v1/internal/browser-executor/*`, `/v1/internal/gateway/browser-executor/**` | Protected by `GATEWAY_BROWSER_EXECUTOR_BEARER_TOKEN` |

---

## Verification & Quality Gates

- **Effective Code Lines**: Enforced by `npm run check:effective-lines --prefix scripts` (target 100–250 lines, hard cap ≤500 for new/modified files, 0 governed source files >500; see [docs/effective-code-lines.md](docs/effective-code-lines.md)).
- **Rust Fast Checks & Consolidated Suites**:
  - Static check: `npm run check:rust:fast --prefix scripts`
  - Unit & suite tests: `cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults` and consolidated integration binaries under `tests/suite_*.rs`.
- **Manifest, Packaging & Operations Contracts**:
  - `python tools/validate-gateway-line-manifests.py`
  - `python -m unittest discover -s tests/python -p "test_*.py"`
- **Routine Packaging vs Formal Release**:
  - Daily manual/isolated verification builds use `tools/package-gateway-devtest.ps1` ([docs/devtest-build.md](docs/devtest-build.md)).
  - Formal immutable releases use `tools/build-gateway-release.ps1` and `tools/package-gateway-release.ps1` ([docs/release-editions.md](docs/release-editions.md), [docs/security-release-gates.md](docs/security-release-gates.md)).
