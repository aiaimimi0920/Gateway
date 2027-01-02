<div align="center">

<img src="apps/desktop/public/favicon.svg" width="72" alt="">

# Neuro Gateway

**One self-hosted AI gateway for your chat apps, coding tools, and services.**

[Download for Windows](https://github.com/aiaimimi0920/Gateway/releases/latest) · [Docker Compose](deploy/README.md#quick-start) · [Public VPS](deploy/vps-nginx.md) · [Quick start](#quick-start) · [Docs](docs/README.md) · [简体中文](README.zh-CN.md)

[![CI](https://github.com/aiaimimi0920/Gateway/actions/workflows/ci.yml/badge.svg)](https://github.com/aiaimimi0920/Gateway/actions/workflows/ci.yml)
[![Docker](https://github.com/aiaimimi0920/Gateway/actions/workflows/docker.yml/badge.svg)](https://github.com/aiaimimi0920/Gateway/actions/workflows/docker.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

</div>

Connect your provider accounts once, then give each app its own Gateway key. You can rotate a provider credential, switch routes, or cap a test app’s usage without reconfiguring every client.

![Gateway Model pool showing Vertex AI as the primary route and Gemini API as the backup for the same model](docs/assets/model-pool.en-US.png)

*Model pool (demo data). Drag Gemini API above Vertex AI to make it the primary route without changing the model ID in your app.*

## What you can do

- **Keep your existing clients.** Use OpenAI Chat Completions or Responses, Anthropic Messages, and Gemini APIs through one gateway. Streaming and tool support depend on the model and channel.
- **Control access per app.** Choose which accounts a key can use, set an expiration date, and limit requests or tokens. Revoke one app’s access without rotating provider secrets.
- **Choose how to route a conversation.** Set a backup channel or a fallback model. Gateway can favor the same eligible account across turns and won’t replay a response once streaming has begun.
- **Trace a slow or failed request.** Search by request ID in **Operations → Request log** to see the requested and actual models, attempted providers, latency, and errors.

Need more than chat? Gateway also has endpoints for embeddings, [web search and page retrieval](docs/search-fetch-tools.md), images, audio, music, and video. Check [provider and channel coverage](docs/providers/roadmap.md) before choosing a provider.

## Quick start

You’ll need a provider account with access to a chat model. Gateway forwards requests to your provider and doesn’t include model credits.

### 1. Start Gateway

**Windows x64:** [Download the latest release](https://github.com/aiaimimi0920/Gateway/releases/latest), extract the entire `Gateway-<version>-windows-x64.zip`, and run `gateway-ui.exe`. The desktop app starts a local server with SQLite. No separate database or Redis is needed.

On a fresh local install with no administrator configured, sign in with the test management token `11011101`. Replace it before sharing the service. **Never use the management token as an app’s API key.**

**Server:** Use the [Docker Compose guide](deploy/README.md#quick-start) to set up Gateway, PostgreSQL, and Redis. Review the bind address and replace the example secrets before starting the stack. For an existing installation, [review migrations first](deploy/README.md#postgresql-and-the-gateway-schema). Public VPS updates also require the [Nginx large-request check](deploy/vps-nginx.md#large-requests-fail-at-nginx-while-small-requests-work).

### 2. Connect a provider and issue a key

In the local console (`http://127.0.0.1:4200/ui/` by default):

1. In **Credential pool**, choose **Add provider**, then **Add account**. Authenticate with the provider and select a chat model your account can use.
2. In **Model pool**, check that the model has an enabled channel. If it’s missing, choose **Add model** to link it to a channel. Copy the model ID.
3. Go to **Keys → New Key**. Name the key after your app and select the group containing the account. Accounts you haven’t grouped belong to `default`. Copy the new **Gateway API key**.

### 3. Send your first message

In an OpenAI-compatible client, set **Base URL** to `http://127.0.0.1:4200/v1`, paste the **Gateway API key**, and select the **model ID** from step 2. Send a short message, then open **Operations → Request log** to see which account handled it.

The **Copy API URL** button gives you the server address without `/v1`. Add that suffix only if your client doesn’t append it automatically. The `/ui/` address is for the console.

<details>
<summary>Try it in PowerShell 7.1+ without installing an SDK</summary>

List the models visible to your key. This checks access to the catalog, not whether the provider can generate a reply.

```powershell
$base = 'http://127.0.0.1:4200/v1'
$key = Read-Host 'Gateway API key' -MaskInput
$headers = @{ Authorization = "Bearer $key" }
(Invoke-RestMethod "$base/models" -Headers $headers).data.id
```

In the same shell, choose a listed model that supports Chat Completions. This sends a real request and may incur provider charges.

```powershell
$body = @{
    model = Read-Host 'Chat model ID'
    messages = @(@{ role = 'user'; content = 'Reply with OK.' })
} | ConvertTo-Json -Depth 4
$reply = Invoke-RestMethod "$base/chat/completions" -Method Post `
    -Headers $headers -ContentType 'application/json' -Body $body
$reply.choices[0].message.content
```

</details>

## Deploying on a VPS behind a reverse proxy

If local requests reach ~99% prompt-cache hit rates on multi-turn coding agents but drop to ~20%–30% behind a default Nginx reverse proxy—or if >32 KiB prompts return HTML `500` or self-hosted models drop tool calls—check these six settings (full templates and checks in the [VPS Nginx runbook](deploy/vps-nginx.md); compare the same model, account, and shared prefix, since affinity preserves cache signals rather than guaranteeing hits):

- **Preserve Codex CLI's underscore `session_id` (and watch the `default_server` trap).** Codex CLI sends `session_id` (underscore), which Nginx drops by default (`underscores_in_headers off;`). On shared `:443` listeners, Nginx only honors `underscores_in_headers on;` in `http {}` or that port's `default_server` (review sibling virtual hosts first). The template keeps `proxy_pass_request_headers off;` and uses `njs` to forward one canonical `session-id`, reject duplicate/conflicting session aliases on Responses and compact, and block underscore headers that would collide with allowlisted `$http_*` variables.
- **Forward streaming and WebSocket traffic (`360s` inactivity timeouts).** Allow HTTP/1.1 upgrades on `GET /v1/responses`, keep the Codex affinity header allowlist (`session-id`, `thread-id`, `x-codex-turn-state`, `x-codex-routing-hint`, etc.) with `large_client_header_buffers 4 32k;`, disable response buffering, and hide `Set-Cookie`. The `360s` read/send timeouts cover idle gaps between frames (above Gateway's 300s Responses WS idle window), not the upstream cache TTL.
- **Avoid shared proxy `upstream { keepalive ...; }` pools.** Gateway scopes `NativeCodexConnection` to each accepted TCP connection (which behind Nginx belongs to the proxy); the template uses 1:1 Responses WebSockets and `Connection: close` on ordinary HTTP requests so session state never bleeds across callers.
- **Keep `/ui/` private and isolate `nginx -t` temp paths (prevents >32 KiB `500`s).** Bind Gateway to `127.0.0.1` (`GATEWAY_CONSOLE_REMOTE_ACCESS=false`) and tunnel to `/ui/`. Never run `sudo nginx -t` without isolating all five `*_temp_path` directories—if `root` takes ownership of `/var/lib/nginx/body`, disk-spilled prompts return Nginx HTML `500`. Validate as a normal user with `python3 deploy/nginx/check-example.py`.
- **Save protocol discovery and verify native tools on self-hosted engines.** For vLLM / SGLang / `llama-server` backends running `--tool-call-parser`, run [protocol discovery](docs/account-discovery.md) so compatible `chat_completions` routes avoid `xml_fallback` prompt collisions, then send a real tool-bearing request to confirm `toolStrategy: "native"` and function-call round-tripping.

- **Check the active Nginx site when clients see 429 without a matching Gateway audit.** The example preserves 200 concurrent requests, 2,000 requests per minute and a burst of 333 per IP. SSE and WebSocket connections share the NAT's allowance. See [edge 429 diagnosis](deploy/vps-nginx.md#http-429-at-the-nginx-edge-with-no-gateway-request-log).
- **Open Operations → Network traffic** to compare application bytes in four directions, compression and continuation by route. Native Responses upstream Zstd and automatic WebSocket deltas are opt-in. See the [transport contract and measurements](docs/responses-transport.md) and [edge upgrade and rollback](deploy/vps-nginx.md#responses-transport-upgrade-and-rollback).

## Where to go next

| I want to… | Read |
| --- | --- |
| Expose Gateway on a VPS behind Nginx | [VPS Nginx reverse proxy & cache tuning](deploy/vps-nginx.md) · [Docker Compose deployment](deploy/README.md) |
| Find a missing model or limit access | [Model discovery and groups](docs/account-discovery.md) · [Local API keys and quotas](docs/local-access-keys.md) |
| Tune routing or investigate retries | [Routing and session affinity](docs/smart-routing.md) · [Retry policy](docs/retry-wait-policy.md) · [Operations](docs/operations-manual.md) |
| Move or upgrade an installation | [Local data directory](docs/local-data-storage.md) · [Backup and restore](docs/sync-backup.md) · [Release editions](docs/release-editions.md) |
| Integrate or contribute | [API surface](ARCHITECTURE.md#public--internal-http-surface) · [Architecture](ARCHITECTURE.md) · [Integration contract](INTEGRATION_CONTRACT.md) · [Documentation index](docs/README.md) |

<details>
<summary>For contributors: build, test, and package from source</summary>

You’ll need Rust `1.98.0`, Node.js `>=22.22.0` with npm, Python 3.11+, and PowerShell on Windows. Clone and check the standalone repository:

```powershell
git clone https://github.com/aiaimimi0920/Gateway.git
Set-Location Gateway
python -m pip install --disable-pip-version-check -r tests/python/requirements.txt
npm ci --prefix scripts
npm ci --prefix apps/desktop
npm run check:effective-lines --prefix scripts
python tools/validate-gateway-line-manifests.py
cargo test --locked -- --test-threads=1
```

Use [devtest](docs/devtest-build.md) for daily Windows builds. For a formal release, follow the [model catalog review](docs/model-display-catalog-release.md) and [security gates](docs/security-release-gates.md) before building:

```powershell
$id = "gateway-desktop-" + (Get-Date -Format "yyyyMMdd-HHmmss")
.\tools\build-gateway-release.ps1 -Edition desktop
.\tools\package-gateway-release.ps1 -Edition desktop -VersionId $id -SkipBuild -UseExampleRoutes
```

For channels that use Node.js browser workers, run these commands from the repository root to install and audit dependencies in the new package:

```powershell
npm ci --prefix "..\Release\Gateway\$id\scripts"
npm run audit:prod --prefix "..\Release\Gateway\$id\scripts"
```

The [full provider evidence matrix](docs/provider-evidence.md) is **source repository only**. Portable packages include `scripts/invoke-gateway-live-provider-canary.ps1` for a dry run by default.

For Docker, `deploy/docker-deploy.sh` prepares the stack. On a fresh loopback deployment, `tools/deploy-gateway-docker.ps1` seeds `GATEWAY_MANAGEMENT_TOKEN=11011101` if unset. A cached Docker build does not prove that the dependency audit was refreshed. Run `.\tools\verify-gateway-docker-stack.ps1 -BuildImage` or pass `--build-arg "GATEWAY_AUDIT_NONCE=$auditNonce"` with a fresh nonce.

</details>

Released under the [MIT License](LICENSE).
