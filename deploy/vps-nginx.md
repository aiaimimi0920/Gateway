# Deploy Gateway on a public VPS behind Nginx

This runbook covers a Linux VPS deployment where Gateway runs on loopback and
Nginx terminates public TLS. Use the [official Docker Compose guide](README.md#quick-start)
to start the runtime first. Before applying the proxy template to a new release,
compare [src/http/router/inference.rs](../src/http/router/inference.rs),
[src/http/request_headers.rs](../src/http/request_headers.rs), and
[src/protocol/codex_wire.rs](../src/protocol/codex_wire.rs) against the allowlisted
routes and headers in [`deploy/nginx/`](nginx/).

## SpringBok VPS

### SSH push: fresh, platform-owned installations

Use a dedicated non-root SSH account on a Linux VPS with Python 3.9+, Docker
and Compose 2.20+. Access to the Docker socket is effectively host administration.
Register its host fingerprint through an independent trusted channel. Generate a
dedicated key in SpringBok and install only its public key, or import a dedicated
private key into the encrypted connection vault. Registry access belongs on the VPS.

Select `gateway-standalone`, a new `sb-` project, an unused loopback port and
the reviewed GHCR image digest. Supply distinct random management and API secrets
at confirmation. The [SSH profile](springbok.ssh.json) pins a specific public
Compose template and the complete PostgreSQL initialization set. The Worker
verifies their combined digest before transfer. The export ZIP alone is not the
source of those files. Update the reviewed profile in both projects when changing
the bootstrap contract; never substitute a moving branch or scan local `.env` files.

SpringBok creates `~/.springbok-<project>`, private `.env`, new named volumes,
PostgreSQL, Redis and Gateway. Do not reuse an existing project or migrate data
implicitly. Verify the new instance before separately changing the proxy. Updates
and image rollback only target the tracked Gateway container, not the database.
Preserve the deployment directory, records and backups; never run bare Compose
commands in it. A missing receipt is not authorization to retry. Complete the
authentication, streaming and continuation checks below even after Docker health passes.

### Separate outbound node client (not an SSH import path)

This opt-in route requires a joined Linux node running SpringBok's separate
`scripts/node-vps.mjs` worker. Follow `ai-docs/vps.md` in the reviewed SpringBok
checkout. It does not install Docker, create a PostgreSQL schema, or change Nginx.
The public [profile](springbok.vps.json) contains no node credential or release approval.

1. Use a complete, reviewed deployment directory, including `postgres/initdb`
   for a new database. A bundle missing these SQL files is not a bootstrap kit.
   Preserve `.env`, data, secrets and backups. Set `GATEWAY_BIND_HOST=127.0.0.1`,
   `GATEWAY_CONSOLE_REMOTE_ACCESS=false` and a strong, unique management token
   of at least 24 characters. Keep registry access and secrets on the VPS.
2. In the private policy use the **existing** Compose project name and exact
   `composeFile`: `docker-compose.local.yml` for bind mounts or `docker-compose.yml`
   for named volumes. Never use the dev stack. Confirm PostgreSQL and Redis are
   healthy in that project before targeting `gateway`. Check migration compatibility
   and back up both PostgreSQL and `/data` before each update.
3. Allow only reviewed digests for `ghcr.io/aiaimimi0920/gateway`. For an existing
   instance verify the current digest first, then select it as the update source.
   For a new instance deploy only after the dependencies are ready. SpringBok uses
   a temporary image override; it does not change `IMAGE_TAG`. Do not run a bare
   Compose `up` later without restoring the intended digest override.
4. A healthy receipt covers Docker health and image identity only. Complete the
   proxy, authentication, streaming and continuation checks below. If rollback is
   compatible, submit the previous digest as a new conditional update. A rollback
   does not undo migrations. For an unknown result stop automation, preserve the
   original job journal and inspect containers, mounts and database state first.

## 1. Start the private runtime

- Pin an official tagged release image (preferably by digest in a local Compose
  override) rather than `latest` or an unreviewed development build. Verify the
  resolved image with `docker compose config --images`.
- In `deploy/.env`, set `GATEWAY_BIND_HOST=127.0.0.1`, `GATEWAY_PORT=4200`, and
  `GATEWAY_CONSOLE_REMOTE_ACCESS=false`. Configure a strong management token,
  issue per-application Gateway API keys, and keep PostgreSQL, Redis, and `/ui/`
  off the public network.
- Verify `http://127.0.0.1:4200/healthz` locally on the VPS and access `/ui/`
  exclusively over an authenticated SSH or IAP tunnel (for example
  `ssh -N -L 127.0.0.1:18420:127.0.0.1:4200 gateway.example.com` -> `http://127.0.0.1:18420/ui/`).

## 2. Install the hardened Nginx edge

The [Nginx template](nginx/) uses `http_auth_request` and the `njs` HTTP module
(for example `libnginx-mod-http-js` on Debian 12) so unmerged inbound headers can
be validated before proxying.

1. Before editing the example, use a non-root account and a trusted Nginx
   installation (1.19.5+ for `-e stderr`), OpenSSL and a matching dynamic HTTP
   njs module. Run `node deploy/nginx/check-headers.mjs` for offline header checks
   and `python3 deploy/nginx/check-example.py` for an isolated `nginx -t`.
   With Python 3.10+ run `python3 deploy/nginx/check-example.py --codex-smoke`
   to exercise the staged virtual host over TLS with a loopback fixture. It
   checks `client_version`, all three speed spellings, SSE, compact, session
   conflicts, response headers, a JSON 409 under inherited error interception,
   and WebSocket upgrade, create, ping and error frames. No production key,
   listener or upstream is used. This is not a test of the deployed site.

   Keep `proxy_cache off` and `proxy_intercept_errors off` local to `/v1/models`,
   `/v1/responses` and `/v1/responses/compact`, and `proxy_next_upstream off`
   on both Responses locations. Preserve the query string and request body;
   `service_tier` is a JSON field, not an HTTP header. Do not expand the header
   allowlist to pass cookies. Check any outer CDN/WAF separately. Active Gateway
   WebSocket turns send downstream Ping frames every 120s; that does not keep
   an idle SSE stream alive or override upstream deadlines.
   The checker uses `nginx -V` to locate modules and identify omitted temp-path
   modules. Override with `--nginx /absolute/path/to/nginx` and
   `--njs-module /absolute/path/to/ngx_http_js_module.so` if needed. It checks
   the shipped example, not your active configuration, certificates or traffic.
2. Provision DNS and TLS certificates for your API hostname, then replace
   `gateway.example.com`, the TLS certificate paths, and (if customized) the
   loopback port `127.0.0.1:4200` in [gateway-vps.conf](nginx/gateway-vps.conf).
3. Install [gateway-api-headers.conf](nginx/gateway-api-headers.conf) and
   [gateway-commandcode-zdr.js](nginx/gateway-commandcode-zdr.js) under
   `/etc/nginx/snippets/`, and enable [gateway-vps.conf](nginx/gateway-vps.conf)
   from the Nginx `http` context (`sites-enabled/` or `conf.d/`). Keep one copy
   of the `map`, `js_import`, `limit_req_zone`, and `underscores_in_headers on;`
   directives in `http {}`.
   Review other virtual hosts first: the underscore setting affects them too.
   Include the header snippet **inside** each applicable location. Nginx
   [inherits proxy_set_header](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_set_header)
   only when the child defines none. The Gemini and realtime locations use
   their own complete sets; do not add a second `Connection` or `X-Api-Key`.
4. Back up the active Nginx configuration, verify the staged config with
   isolated temp directories, then reload Nginx. Check worker permissions and
   the listener's default server, including its large header buffers.

## 3. Diagnosing lower prompt-cache hit rates behind a proxy

For official Gemini chat, first compare the upstream error summary and reported
usage: an unsupported thinking level is an application/model compatibility
error, not a proxy cache failure. A blank cache count is unknown, not zero.
Forward the provider's optional `usageMetadata.cachedContentTokenCount` as
`usage.prompt_tokens_details.cached_tokens`; never manufacture a hit for an
identical prompt or add cached tokens to the prompt total a second time.

Compare equivalent requests before and after the proxy. The following settings
preserve session signals; they do not guarantee cache placement, TTL or hit rate.

1. **Underscore `session_id` + multi-vhost `default_server` trap:**
   Codex clients may send `session_id` instead of Gateway's canonical `session-id`.
   With [Nginx defaults](https://nginx.org/en/docs/http/ngx_http_core_module.html#underscores_in_headers)
   the underscore form is marked invalid and ignored. On shared listeners the
   default server's setting can apply before virtual host selection.
   - **Fix in [gateway-vps.conf](nginx/gateway-vps.conf) and [gateway-commandcode-zdr.js](nginx/gateway-commandcode-zdr.js):**
     Set `underscores_in_headers on;` in `http {}`, keep
     `proxy_pass_request_headers off;` and inspect `r.rawHeadersIn`. Nginx
     `$http_*` variables conflate hyphens and underscores; the template rejects
     underscore spellings that would collide with allowlisted protocol headers
     (such as `X_Api_Key`, `Thread_Id`, or `X_Cmd_Zdr`), while letting
     `proxy_pass_request_headers off;` silently drop unrelated third-party
     underscore headers. Each session spelling may
     occur once; values must be identical if both occur (1–1024 printable ASCII
     bytes). Invalid sessions yield `400` on the two exact Responses locations;
     elsewhere the session is omitted, not merged. These are untrusted hints,
     not credentials. Gateway's separate session-hint capture has a 256-byte
     trimmed limit; the Codex wire validator is not that hint store.
2. **Responses WebSockets, affinity headers, and `>= 360s` stream timeouts:**
   Allow HTTP/1.1 WebSocket upgrades on `GET /v1/responses`, forward the
   reviewed Codex session and routing headers (`session-id`, `thread-id`,
   `x-codex-turn-state`, `x-codex-routing-hint`, `x-codex-window-id`,
   `x-codex-turn-metadata`, `x-codex-parent-thread-id`, `originator`,
   `user-agent`), keep `proxy_buffering off;` and `proxy_hide_header Set-Cookie;`,
   and set `proxy_read_timeout 360s; proxy_send_timeout 360s;`. These are
   inactivity intervals, not a total deadline. Gateway waits 300s for the
   next idle Responses WS frame. The edge requires HTTP/1.1, a numeric WebSocket
   version, a bounded Base64-token `Sec-WebSocket-Key`, and an `Upgrade`
   connection token (leaving strict RFC 6455 key validation to Gateway so
   malformed handshake probes receive a clear `400` rather than `405`). It sends
   `Connection: close` for ordinary requests. The template's 32 KiB header buffers accommodate the 16 KiB
   `x-codex-turn-metadata` value plus framing. Nginx rebuilds headers in
   template order; Gateway can preserve only the order it receives.
3. **No shared Nginx HTTP `upstream { keepalive ...; }` pool across callers:**
   Gateway scopes `NativeCodexConnection` upstream transport pools per downstream
   TCP connection, which here is a connection from Nginx, not necessarily
   the original caller. Use 1:1 `/v1/responses` WebSockets plus canonical
   `session-id` forwarding instead of shared reverse-proxy HTTP keepalive pools.
4. **Protocol-faithful payload and header allowlisting:**
   Keep JSON bodies and supported query strings intact (`prompt_cache_key`,
   `previous_response_id`, Claude `cache_control`, Gemini `cachedContent`,
   `?beta=`, `?alt=sse`). Never forward browser `Cookie`, `Set-Cookie`,
   `x-internal-api-key`, `x-management-token`, `x-neuro-account-group`, or
   `x-gateway-routing-order` from public callers.
5. **Native tool discovery for self-hosted `openai_compatible` engines:**
   When routing through Gateway to self-hosted vLLM, SGLang, or `llama-server`
   backends, save the [protocol discovery](../docs/account-discovery.md)
   results for the account. A selected matching native endpoint can bypass XML
   injection. Otherwise the fallback looks at adapter policy and the last
   model ID component (e.g. `org/Qwen3.5-32B`, not `org/Qwen2.5-32B`).
   Discovery does not test the model's tool parser. Check `toolStrategy`
   (`native` vs `xml_fallback`) on a tool-bearing request, then verify the
   actual function call, arguments and result round trip.

## 4. Supported public routes in the template

This is a subset of the router. No trailing slash aliases, `/v1/new-api/*`,
stored response ID operations or experimental native session routes are
published. Unlisted paths normally return `404`; server-level header checks
can reject malformed requests first. Never send secrets in query strings.

| Client / operation | Public path and edge behavior |
| --- | --- |
| Codex / OpenAI Responses | `POST /v1/responses` (JSON/SSE) and HTTP/1.1 WebSocket upgrade on `GET /v1/responses`. Canonicalizes `session_id` / `session-id` -> `session-id`, rejects alias conflicts with `400`, and forwards reviewed Codex affinity headers. |
| Codex remote compaction | `POST /v1/responses/compact` (buffered JSON, omit `stream`). The proxy preserves the body; Gateway only reuses original bytes when the planned JSON is semantically unchanged. |
| Chat Completions, Completions, Claude Messages | `POST /v1/chat/completions`, `/v1/completions`, `/v1/messages`, `/v1/messages/count_tokens`. Preserves route-scoped session/client headers (`Anthropic-Version`, `Anthropic-Beta`, `x-claude-code-session-id`, and `?beta=` on Messages and `count_tokens`). |
| Gemini API-key discovery, counting, and generation | `GET /v1beta/models` (`pageSize` / `pageToken`), `GET /v1beta/models/{model}`, and `POST /v1/models/{model}:generateContent`, `:streamGenerateContent`, `:countTokens` (also `/v1beta`). Maps `X-Goog-Api-Key` to `X-Api-Key` as a Gateway credential, allows `alt=sse` on generation only, and rejects URL API keys. |
| CommandCode | `POST /v1/systemone` (and `X-Cmd-Zdr: 1` on `/v1/systemone` or `POST /v1/responses`). Malformed, repeated, or unsupported `X-Cmd-Zdr` headers fail closed with `400`. |
| Realtime and Gemini Live | `GET /v1/realtime` and `v1alpha` / `v1beta` `BidiGenerateContent` WebSocket paths. `auth_request` verifies a valid Gateway key via `/v1/models` before returning HTTP `101`. |
| Web search | Authenticated `POST /v1/search` only, with `model: "search"` or a dedicated operation and `query`. Verify returned sources and audit attribution. No streaming, public Fetch, Research or management routes. |
| Catalog, embeddings, images, audio | Explicit locations for `/v1/models`, `/v1/embeddings`, `/v1/images/generations`, `/v1/images/edits`, `/v1/audio/transcriptions`, and `/v1/audio/speech`. `/ui/`, `/healthz`, and internal routes return `404`. |

## HTTP 429 at the Nginx edge with no Gateway request log

A client may report `exceeded retry limit, last status: 429 Too Many Requests`
(including during remote compaction) even when Gateway's request log has no
matching error. Nginx can reject the request **before** it reaches Gateway.
Check the active virtual host and Nginx error log (for example
`/var/log/nginx/error.log` on Debian). A `limiting connections` entry names
the concurrency zone; `limiting requests` names the request-rate zone.
Correlate time, method and path with the client and Gateway audit; a missing
audit alone does not establish the cause. Remote compaction V2 may use
`/v1/responses`, not only `/v1/responses/compact`.

The shipped template intentionally uses a conservative per-source-IP
concurrency limit of 6, shared by clients behind the same NAT. Long-lived SSE
and WebSocket requests occupy capacity; on HTTP/2 or HTTP/3 Nginx counts each
concurrent request separately. For a deployment whose measured resources and
access policy support higher concurrency, configure the existing zone and
server directive accordingly. For example, a 200-concurrent-request ceiling:

```nginx
# http context (reuse the existing zone; do not declare it twice)
limit_conn_zone $binary_remote_addr zone=gateway_vps_gateway_api_conn:10m;

# Gateway server context (replace its existing limit_conn directive)
limit_conn gateway_vps_gateway_api_conn 200;
limit_conn_status 429;
```

This example changes only ingress concurrency, not provider quotas, Gateway
authentication or the separate request-rate controls. The template uses `limit_req_zone ... rate=60r/m` and
`limit_req ... burst=10 nodelay`. Rate is a sustained per-IP admission
rate, not a calendar-minute counter, and burst is a separate allowance.
If a server has been sized and authorized for a higher arrival rate, change
the existing zone's rate independently. For example, an opt-in ceiling of
2,000 requests/minute (~33.3 requests/second), and an optional proportionally
scaled burst of 333 (10 × 2,000 / 60, rounded to the nearest integer):

```nginx
# http context (replace the existing rate zone declaration)
limit_req_zone $binary_remote_addr zone=gateway_vps_gateway_api_rps:10m rate=2000r/m;

# Gateway server context (replace the existing burst; retain 429 status)
limit_req zone=gateway_vps_gateway_api_rps burst=333 nodelay;
limit_req_status 429;
```

With `nodelay`, admissible bursts are processed without artificial delay;
`burst` is the maximum tolerated excess over the configured rate, not an
additional concurrency allowance. Independent limits still apply: even with
burst 333, 200 is the concurrency ceiling. The 200 / 2,000 / 333 settings are
an opt-in example, not template defaults or measured throughput guarantees. Size the
limit to observed simultaneous sessions, worker/file-descriptor capacity,
memory and upstream constraints; keep bounded abuse protection. Do not
disable limits or increase provider quotas to conceal actual upstream 429s.

Validate the staged configuration using the isolated temp-directory procedure
above, reload Nginx gracefully, verify health/authentication and the
large-body gate below, and observe new edge rejection counts and resource
usage before increasing load. For troubleshooting, use a minimal access log
(if enabled) with request ID, timestamp, method, path without query, status
and upstream status; keep credentials, session headers, prompts and request
bodies out. An edge-generated 429 should be distinguishable from a forwarded
upstream 429 even if the request never enters Gateway.

References: [Nginx connection limiting](https://nginx.org/en/docs/http/ngx_http_limit_conn_module.html)
and [request rate limiting](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html).

## Large requests fail at Nginx while small requests work

For `413`, check the Nginx error log for `client intended to send too large body`
before looking for a Gateway audit. The template keeps the server limit at
32 MiB but permits 128 MiB on the exact `/v1/responses` and
`/v1/responses/compact` locations. This is a serialized request size, not a
token limit. Both layers must admit the request: Gateway defaults to 50 MiB.
For unmanaged Compose, enable the three settings together in the deployment
environment (see [the example](.env.example)) and recreate only Gateway:

```dotenv
GATEWAY_MAX_REQUEST_BODY_BYTES=134217728
GATEWAY_MAX_BODY_CHAT_COMPLETIONS=52428800
GATEWAY_MAX_BODY_RESPONSES=134217728
```

The chat setting pins the fallback used by other inference families. Preserve
any stricter site-specific limits. For SpringBok SSH deployments with persistent
objects at `/data/objects`, use `set-request-body-limits` on the original
instance (`responsesMiB: 128`, or `50` to restore the default). This recreates
only Gateway, not Nginx. Never edit the tracked `.env` or checks by hand.
Check memory, concurrency and request-buffer disk space first. Test
both locations anonymously with a valid JSON body above 50 MiB (expect JSON
`401`), then verify 128 MiB + 1 byte is rejected with `413` and the 32 MiB
limit still applies to chat. A `100 Continue` alone proves only header admission.

A common Nginx failure after root-run syntax tests is `500 text/html` on prompts
large enough to spill to disk (depending on `client_body_buffer_size`), while tiny requests still succeed
and no audit row reaches Gateway (`open() "/var/lib/nginx/body/..." failed (13: Permission denied)`).

- Never run `sudo nginx -t` against a scratch config unless all enabled temp paths
  (`client_body_temp_path`, `proxy_temp_path`, `fastcgi_temp_path`,
  `scgi_temp_path`, `uwsgi_temp_path`) point to a dedicated scratch directory,
  as implemented in [check-example.py](nginx/check-example.py).
- Verify ownership of `/var/lib/nginx/*` matches the running worker user (for
  example `www-data:www-data` with `0700` on Debian); do not `chown -R` broadly
  or make temp directories world-writable.

Run these acceptance checks after every edge change:

1. **Boundary & large-body gate (anonymous):**
   - `GET /ui/` -> `404`
   - Unauthenticated `GET /v1/models` -> Gateway JSON `401`
   - Conflicting `session_id: a` + `session-id: b` on `POST /v1/responses` or
     `GET /v1/responses` WebSocket -> `400`
   - Unauthenticated `32 KiB` and `256 KiB` `POST /v1/chat/completions` ->
     Gateway JSON `401` (never Nginx HTML `500`):

```bash
python3 - <<'PY'
import json
from urllib.error import HTTPError
from urllib.request import Request, urlopen

url = "https://gateway.example.com/v1/chat/completions"
for size in (32 * 1024, 256 * 1024):
    body = json.dumps({
        "model": "synthetic",
        "messages": [{"role": "user", "content": "x" * size}],
    }).encode()
    try:
        with urlopen(Request(url, body, {"Content-Type": "application/json"}), timeout=15):
            raise SystemExit("FAIL: anonymous request was accepted")
    except HTTPError as error:
        content_type = error.headers.get_content_type()
        if (error.code, content_type) != (401, "application/json"):
            raise SystemExit(f"FAIL: {size} bytes -> {error.code} {content_type}")
        print(f"PASS: {size} bytes -> Gateway 401")
PY
```

2. **Prompt-cache affinity gate (authorized):**
   - With a scoped test key and approval for potential usage charges, send 4–5
     consecutive `/v1/responses` turns with stable `session_id` and
     `prompt_cache_key` and the same sufficiently long cacheable prefix. Compare
     the selected account in **Operations → Request log** and upstream
     `cached_tokens` (when reported) against direct requests. Record account
     changes and missing usage separately; neither proves a cache miss.
