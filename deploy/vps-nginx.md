# Deploy Gateway on a public VPS

This runbook covers a Linux VPS with Gateway behind Nginx. Use the
[official Docker Compose guide](README.md#quick-start) to start the runtime.
The proxy example is based on Gateway **V0.1.6**. Before applying it to a
different release, compare the [inference router](../src/http/router/inference.rs)
and [request-header handling](../src/http/request_headers.rs) with the example.
This is a reference deployment, not permission to change a live VPS.

## 1. Start the private runtime

- Use an official versioned release image, preferably pinned by digest in a
  local Compose override. Review the resolved image with `docker compose config --images`;
  do not rely on `latest` or build a moving branch for production. A private
  registry should use a pull-only credential from the host's secret store.
- In the official Compose `.env`, set `IMAGE_TAG` to the reviewed release,
  `GATEWAY_BIND_HOST=127.0.0.1`, `GATEWAY_PORT=4200`, and
  `GATEWAY_CONSOLE_REMOTE_ACCESS=false`. Set a non-default management secret,
  provision public API keys through Gateway, and set matching database credentials.
  Keep the database, Redis, and management interface off the public network.
- For a fresh install, follow the Compose initialization steps. For migration,
  use the documented backup/import for the actual storage mode. Do not copy
  a live SQLite database without a consistent snapshot or apply a fresh
  PostgreSQL baseline to existing data. Verify credentials and key visibility
  without printing secrets, and retain a tested rollback backup.
- From the VPS, check `http://127.0.0.1:4200/healthz` and confirm only Nginx serves
  the public API port. Manage the console over an authenticated private connection,
  such as SSH/IAP or a VPN. If a containerized console requires its own loopback
  origin, use a private relay to that loopback; do not turn on remote console access.

## 2. Install the Nginx edge

The [Nginx example](nginx/) uses Nginx with `http_auth_request` and the njs HTTP
module loaded (for example `libnginx-mod-http-js` on Debian 12). njs reads
unmerged headers for the privacy check. Check the installed module and config
before enabling this site. The three sample files contain no deployment secrets.

1. Provision DNS and a trusted TLS certificate for your API hostname; configure
   renewal with your usual ACME method. Replace `gateway.example.com`, the TLS
   certificate paths and, if needed, the private upstream port in
   [gateway-vps.conf](nginx/gateway-vps.conf).
2. On Debian-style deployments, install [gateway-api-headers.conf](nginx/gateway-api-headers.conf)
   and [gateway-commandcode-zdr.js](nginx/gateway-commandcode-zdr.js) under
   `/etc/nginx/snippets/`, using their exact filenames. Install the site file
   under `sites-available/` and enable it using the distribution's normal include.
   Other installations can use equivalent include paths. Keep one copy of the
   maps and rate-limit zones in the Nginx `http` context.
3. Validate the example with `python3 deploy/nginx/check-example.py` from the checkout. Back up the current edge configuration, run `nginx -t` on the intended live config, then reload Nginx.
   Roll back the site and both snippets together if public checks fail. Do not
   restart Gateway or re-enable a paused key to validate a proxy-only change.
   If a CDN sits in front, run the same checks through the public hostname and
   ensure that it forwards WebSockets, does not cache API responses, and does
   not log credentials or request bodies.

## 3. Preserve the protocol, not client-supplied identity

| Client / operation | Public path and required behavior |
| --- | --- |
| Codex / OpenAI Responses | `POST /v1/responses` for JSON/SSE; only a valid WebSocket GET upgrade on that path. Preserve the reviewed session, thread, window, turn-state and routing-hint headers, vendor beta negotiation and the corresponding safe response headers. |
| Codex remote compaction | `POST /v1/responses/compact`, not streaming or a WebSocket. Preserve the body and cache key. Requires a native Codex Responses upstream; routing a generic chat model is not a fallback for compaction. |
| Chat Completions, legacy Completions, Claude Messages | `POST /v1/chat/completions`, `/v1/completions`, `/v1/messages`. Preserve the route-scoped client and session headers; Messages includes `Anthropic-Version`, `Anthropic-Beta`, the Claude Code session ID and `?beta=` when sent. |
| Gemini API-key generation | `POST /v1/models/{model}:generateContent` or `:streamGenerateContent`, also under `/v1beta`. Accept the SDK's `X-Goog-Api-Key` as a Gateway credential and map it to `X-Api-Key`, not an upstream provider credential. Accept no query or `alt=sse`; reject URL keys. The V0.1.6 tracker for native model discovery and Gemini/Claude token counts is [#60](https://github.com/aiaimimi0920/Gateway/issues/60). |
| CommandCode | `POST /v1/systemone` preserves the structured payload and project header. On System One and `POST /v1/responses`, a single exact `X-Cmd-Zdr: 1` is forwarded; empty, malformed, duplicate or unsupported requests fail closed. Transport validation does not certify upstream retention. |
| Realtime and Gemini Live | `GET /v1/realtime` and the exact `v1alpha` / `v1beta` `BidiGenerateContent` WebSocket paths in the sample. In V0.1.6 these handlers can accept the socket before an inference turn is authenticated. The edge must verify a Gateway key on the internal authorization subrequest before sending HTTP 101; the app still authorizes inference. Use headers, not URL credentials. |
| Other common API paths | Model catalog, embeddings, image generation/edits, audio transcription/speech are listed explicitly. Ordinary GET on a POST path is not a WebSocket upgrade. Unlisted routes, stored-response operations, health internals and management stay private. |

- Keep the payload and supported query fields intact; don't strip
  `prompt_cache_key`, `previous_response_id`, Claude `cache_control`,
  or Gemini `cachedContent`. Disable proxy buffering on streaming routes,
  so the client receives incremental events rather than only the final payload.
- Keep a route-specific allowlist. Do not forward arbitrary `Cookie`,
  browser `Set-Cookie`, operator identity, management credentials, provider
  overrides, or `X-Gateway-Routing-Order` from the internet. Gateway can maintain
  its own authenticated upstream session cookies. Stable account selection is
  configured server-side; a client-supplied ordering header is not a prompt-cache
  key.
- When adding a client, review the actual tagged source plus a redacted request
  or synthetic fixture. Add approved protocol headers by path, and fail closed
  when a requested security control is unsupported. Do not enable underscores
  on all inbound headers to solve one client's legacy alias.

## 4. Acceptance before handoff

| Check | Expected result |
| --- | --- |
| Unauthenticated `GET /v1/models` and well-formed inference POST | `401`, no upstream call |
| Bad key on any realtime upgrade | No HTTP 101; `401` (or an explicit denial) |
| Plain GET on Responses, wrong methods, public console or unlisted endpoints | `405` where method is invalid; public management and unlisted paths `404` |
| CommandCode malformed/duplicate privacy header | `400`; compatible valid request reaches Gateway with one header |
| Synthetic proxy regression | Gateway-facing JSON bytes and supported queries match; SSE chunks and end event survive; successful WebSocket fixture exchanges two messages on one connection; cookies and internal headers do not arrive |
| Authorized live checks | With a scoped test credential, verify one representative response per required protocol; for Codex, run two turns on one WebSocket and continue after one compaction. A mock HTTP 101, `/v1/models` 200 or an anonymous 401 does not prove upstream inference. |

For a cache comparison, keep the same session, model and credential; exclude
the first warm-up request and canceled requests. Report both the proportion
of successful requests with any cache hit and cached input tokens divided
by all input tokens. Separate mid-session account switches from same-account
misses. Do not publish tokens, histories, production paths, or raw logs in
a deployment receipt.

## Large requests fail at Nginx while small requests work

A real failure mode is `500 text/html` for JSON bodies large enough to spill to
disk, with small API requests still working and no audit row in Gateway. Check
the Nginx error log for `open() ... Permission denied` on its request-body
temporary directory. This is an edge failure, not a model failure.

- Check the **effective** temporary paths and running Nginx worker identity on
  that host. Restore the configured directory's owner and group to the worker's
  intended values, with restrictive permissions (typically `0700` for a dedicated
  spool). On Debian this may be `/var/lib/nginx/body` and `www-data`; do not
  assume them elsewhere. Verify the parent path is traversable by the worker.
  Do not recursively chown Nginx state or make the directories world-writable.
- Do not let isolated Nginx runs use the service's temp directories. A custom
  `-p`, loopback listener or `nginx -t` alone does not isolate compiled-in
  absolute paths. Use [the isolated example checker](nginx/check-example.py), or
  explicitly set `client_body_temp_path`, `proxy_temp_path`,
  `fastcgi_temp_path`, `scgi_temp_path` and `uwsgi_temp_path` to separate paths
  in a private scratch directory. Do not repair ownership by increasing limits
  or disabling request buffering as a workaround.
- Every deployment, reload and rollback must include large-body acceptance:
  send synthetic JSON at **32 KiB and 256 KiB** over the normal HTTPS endpoint
  without a key; expect Gateway's JSON **401**, not Nginx HTML 500.
  Then, when an authorized test key is available, verify a benign 32 KiB stream
  returns **200** and its terminal event. Treat this as a deployment gate, not a
  substitute for the existing small-request, auth and protocol tests.

```bash
# No credentials or real prompts. Replace the example hostname first.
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

Only move the stable deployment to another tagged release after a snapshot,
a scoped smoke test, and confirmation that rollback still works. Record the
image digest, enabled protocol paths, checks passed, and anything not tested.
