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

### Read the installed version without changing the instance

For SSH Compose installations, follow the current SpringBok `ai-docs/api.md`.
Use the approved deployment API origin and the existing, narrowly scoped
deployment key. Use a private client, reject redirects and never print tokens,
CSRF values, service records or connection details. Access administrators manage
SSH connections. The optional deployment-key `sshTargets` grant is separate
from ordinary cloud service access and management keys.

1. Read `GET /api/v1/session`. Require `services` and `versions` in
   `capabilities.sshCompose`. If unavailable, use the authorized operator's
   read-only inspection. The ordinary `/api/v1/deployments/services` index
   does not enumerate SSH Compose projects.
2. Read `GET /api/v1/ssh/services`. Match the approved `gateway-standalone`
   project, connection, repository and instance. Check for pending or unknown
   tasks. The `current` object is a historical receipt. Keep the existing host
   loopback port, which may differ from the container port and the example.
3. Use the exact six fields `connection`, `project`, `app`, `port`, `instanceId`
   and `previousTaskId` from that entry for the read-only
   `POST /api/v1/ssh/versions` query. Send JSON with the authorized origin,
   Bearer header and this session's `x-csrf-token`. Check the returned parent
   IDs, `health`, `image`, `version` and `sourceCommit`. If allowed, use the same
   fields with `POST /api/v1/ssh/releases` to compare the tag and commit.
   Refresh the index if the parent changed. Treat a missing version as unknown.
4. No plan, verification task, submit or reconciliation is needed to read the
   installed version. These queries do not read Nginx files or certify a SQL
   migration. Inspect both separately as described below.

**Check the SSH bootstrap snapshot separately from the running image.** On
2027-01-02, the reviewed SpringBok `cloud/gateway-ssh.json` referenced Gateway
`bb6bce1a` (Compose and SQL 001–012). This repository's `springbok.ssh.json`
references `0315a86f` (the same Compose plus 013). Both sets matched their
individual digests. Neither includes Nginx. The current Worker source and the
live control-plane deployment can differ. For a new installation, compare
the two manifests, review 013, synchronize `commit`, `files` and `bundleDigest`
together in SpringBok, then verify `cloud/ssh-profiles.mjs` and the SSH
installation/receipt tests. Changing the list may trip file-integrity checks on
existing projects. Retain the original profile for existing receipts until a
reviewed profile migration supports both sets. Do not copy new files over a
tracked installation.

An image update does not apply SQL on a populated volume. Check
`gateway reconcile-storage --status` privately. If the route authority schema or
active revision is missing, use the [storage runbook](../docs/server-storage-authority.md)
and a separate reviewed DBA operation before changing routes. The transport
meter uses existing audit JSON and needs no additional tables. Never force
reconciliation just to turn on a transport flag. The SSH worker checks the
hash of `.env` and the tracked files. Use the private route options below on
managed instances. Do not edit checksums or attempt to pass arbitrary environment
variables through `set-request-body-limits`. No SBA bundle, Nginx generator or
new SpringBok action is required for these route options.

[The isolated pre-013 test](../tools/perf/transport_legacy.py) starts PostgreSQL
with SQL 001–012 and a synthetic existing access catalog. It checks that an
authorized request and an ungranted request stay distinct, that audit totals
survive restart and Redis loss, and that Gateway still reports
`migration_required`. This does not certify the live schema. For legacy
projects leave route opt-ins disabled until an active authority revision has
been verified.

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

## Responses transport upgrade and rollback

The [implementation and test evidence](../docs/responses-transport.md) cover
both direct and proxied requests. The following is an operator procedure for a
separately approved change window. A healthy image alone says nothing about the
outer proxy or upstream feature support.

### 1. Capture the effective baseline privately

Back up the active site, shared snippets, njs file and their permissions.
Record the exact running image digest, immutable release revision, SpringBok
receipt, health, PostgreSQL backup and existing route revision. Capture the
effective configuration on the host. Use the actual service binary, prefix
and configuration arguments in place of `nginx` if different. `-T` also runs
the syntax test. Keep its raw output local and private. Check worker access to
temporary directories as described below, particularly after root-run tests.

```bash
set -o pipefail
umask 077
review=$(mktemp -d)
nginx -T > "$review/before.conf" || exit 1
python3 deploy/nginx/check-effective.py < "$review/before.conf" > "$review/before.json"
cat "$review/before.json"
```

The checker supports the reviewed `neuro_` and `gateway_vps_` layouts, including
shared includes. Use `--server-name` to disambiguate exact server names. Exit
1 means one or more rules require review. An old whitelist can fail only
`postEncoding` on both locations. Exit 2 means the dump could not be isolated
or parsed. Inspect it privately. The JSON contains fixed checks only.
The checker matches the reviewed method guards, upgrade maps, session
normalization and the complete Responses header list. It also checks the
internal auth subrequest for configured realtime and Gemini sockets. It
flags extra headers, changes to their sources and unreviewed access logs on
the two POST locations. It recognizes disabled access logs or explicit formats
using only the numeric variables reviewed below. A legitimate custom header,
variable or log label can require manual review. Confirm the njs source,
inherited security rules, TLS, upstream identity, CDN settings, auth subrequests,
request-body temporary paths, error logs, permissions and rotation separately.
The dump does not contain imported JS source. Do not remove site protections
or overwrite the live allowlist to satisfy a template check.

### 2. Preserve the edge, enable only the required fields

If all existing checks and forwarded headers already match, leave Nginx
untouched. Do not replace a customized site with the repository example.
With `proxy_pass_request_headers off`, an older shared allowlist can forward
Content-Type, authentication and session fields while omitting Content-Encoding.
To enable **compressed client uploads** in that layout, merge just
these additions into the existing scopes and update the duplicate-header guards.
Upstream-only compression and WS deltas need no new HTTP header at the edge.

```nginx
# Once in http {}, alongside the existing conditional upgrade maps
map $request_method $neuro_request_encoding {
    default "";
    POST $http_content_encoding;
}

# Add this one directive inside EACH existing exact location
# /v1/responses and /v1/responses/compact, beside the shared include
proxy_set_header Content-Encoding $neuro_request_encoding;
```

For an existing site, [prepare-responses-encoding.py](nginx/prepare-responses-encoding.py)
can generate a unified diff on a **private copy**. The tool accepts one site
file with both exact locations and the rate zone, or one reviewed njs module.
Use individual files, not the combined `nginx -T` dump. It changes no file
and never signals Nginx. The diff can include private context lines. Do not
upload it. A successful empty diff means the expected lines were found. A
nonzero exit requires local inspection, including partially applied changes.

```bash
set -euo pipefail
umask 077
# Set SITE and VALIDATOR to independently confirmed, resolved source paths.
# Use the private review directory from step 1, outside all include globs.
cp -- "$SITE" "$review/gateway-site.conf"
cp -- "$VALIDATOR" "$review/gateway-validator.js"
python3 -I deploy/nginx/prepare-responses-encoding.py site \
  < "$review/gateway-site.conf" > "$review/site.patch"
python3 -I deploy/nginx/prepare-responses-encoding.py validator \
  < "$review/gateway-validator.js" > "$review/validator.patch"
(
  cd "$review"
  for change in site.patch validator.patch; do
    if test -s "$change"; then
      patch --batch --forward --fuzz=0 --dry-run -p1 < "$change"
      patch --batch --forward --fuzz=0 -p1 < "$change"
    fi
  done
)
```

Review the two candidates, the original includes and the existing njs checks.
Only the POST map, the two coding headers and missing request-header guards
should change. Preserve private backups, ownership, permissions, symlink
targets and any security labels. Recheck the originals for drift before
installing the reviewed files atomically. Restore the originals on failure.
Never leave backups or half-written files in an included directory. Run the
syntax check, reload and verify the actual service as described below.

- Keep `proxy_http_version 1.1`, `proxy_pass_request_headers off`, the existing
  Content-Type, Authorization, X-Api-Key, session/affinity, thread, Codex
  window/turn/metadata, privacy, tracing and Accept allowlist. Preserve
  `proxy_hide_header Set-Cookie`. Nginx owns Content-Length and chunking.
  Remove any manual overrides on these two locations before enabling uploads.
  Reject duplicate Content-Type or Content-Encoding fields, blank coding and
  underscore aliases in the existing raw-header njs validator. Merge the changes
  from [the validator](nginx/gateway-commandcode-zdr.js) without renaming local
  functions. Do not add the coding to the common include used by other APIs.
- Keep `GET /v1/responses` restricted to validated upgrades and POST on the
  same path for JSON/SSE. Forward Connection, Upgrade, Sec-WebSocket-Key and
  Sec-WebSocket-Version only as in [the conditional maps](nginx/gateway-vps.conf).
  Ordinary HTTP keeps its existing non-upgrade Connection value. The current
  Gateway client-facing socket does not negotiate extensions. Do not promise
  permessage-deflate on its behalf. Gateway negotiates it independently with
  the provider. Do not rewrite bodies or IDs. Keep compact POST-only, the
  separate realtime and Gemini `auth_request` controls, and the default 404.
- Preserve `proxy_buffering off`, `proxy_cache off`, `proxy_next_upstream off`,
  `proxy_intercept_errors off`, and both proxy timeouts at 360s on the two
  exact locations. An active WS turn pings every 120s. The next-create idle
  timeout is 300s. SSE sends a comment after 5s of silence between complete
  events. A connection heartbeat cannot extend a model's request budget.
- Retain 32 MiB at server level, 128 MiB at the two exact locations and the
  [matching Gateway limits](#large-requests-fail-at-nginx-while-small-requests-work).
  Preserve [200 / 2,000 / 333](#http-429-at-the-nginx-edge-with-no-gateway-request-log).
  Keep request buffering at its site setting (default on). Larger uploads can
  spill to private temporary files. Check owner, free space and write latency.
  Only after a local comparison consider `proxy_request_buffering off` inside
  these two locations. It ties Gateway capacity to slow uploaders earlier.
  Keep timeouts, size checks and the no-replay policy. Never switch it globally.
  Response gzip cannot decode an incoming Zstd entity.

### 3. Validate the edge and Gateway in the deployment window

If the public hostname uses Cloudflare, review the actual zone and plan first. Cloudflare lists
[upload ceilings](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/4xx-client-error/error-413/)
of 100 MB on Free and Pro and 200 MB on Business. A zone can impose a smaller
limit. A 128 MiB origin limit alone cannot guarantee acceptance. The
[compression rules](https://developers.cloudflare.com/speed/optimization/content/compression/)
cover responses. Verify incoming Content-Encoding and body integrity separately
with a controlled staging origin. Check [connection limits](https://developers.cloudflare.com/fundamentals/reference/connection-limits/)
for quiet POSTs, especially compact. The [WebSocket policy](https://developers.cloudflare.com/network/websockets/)
applies WAF rules at the handshake and can close idle connections. Keep per-turn
authorization, test Ping/Pong and verify that reconnecting starts a new session.

1. Run the isolated `check-example.py --codex-smoke` and the real Gateway
   [loopback checks](../docs/responses-transport.md). Use a non-production
   replica of any extra WAF, CDN or custom rules for authenticated tests.
   If Cloudflare is present, check its WebSockets policy, upload ceiling,
   idle timeout, coding pass-through, origin TLS and trusted original-IP
   chain through the normal protected hostname. Preserve Access and WAF rules.
   If a probe fails, keep the affected feature off. Never bypass the proxy.
2. Deploy only the reviewed Gateway digest through the original management
   path after approval. Capture the old baseline before the change.
   Confirm the receipt, dependency health and loopback `/readyz`. If and only
   if the edge changes, test staged changes, install the minimal reviewed diff,
   run `nginx -t` and gracefully reload the service on success. A reload keeps
   old long-lived connections on their previous worker. Use fresh connections
   when validating the change.

```bash
nginx -T > "$review/after.conf" || exit 1
python3 deploy/nginx/check-effective.py < "$review/after.conf" > "$review/after.json"
diff -u "$review/before.json" "$review/after.json"
# Inspect the full diff only in a private local terminal. Never attach it to tickets.
diff -u "$review/before.conf" "$review/after.conf"
```

3. Expect only the intended changes. A diff exit of 1 indicates differences.
   Confirm anonymous and invalid-key `/v1/models` requests are refused and
   a valid test credential can read the catalog. For managed SSH use
   `verify-api`. Confirm public `/v1/internal/gateway/analysis/traffic` and
   `/ui/` remain closed. Anonymous WebSocket upgrades must still be rejected
   on Responses and any enabled realtime and Gemini bidirectional paths.
   Test standard and Zstd POST with valid small JSON
   and **no credential** against protected create and compact paths. Both
   must reach the same authentication rejection. A decompression or JSON
   error on only the coded request suggests a stripped or altered entity.
   In staging, additionally verify real Upgrade, two authorized turns,
   native output and tool equality, cancellation, quiet-stream heartbeat,
   bounded large requests and edge rate limits. Never load-test the public
   host or call a paid model without separate approval.
4. With verified upstream capability, use **Provider settings → Responses
   transport** on matching native providers. Both options can be saved in the
   same protected route revision if both are supported. For an API-managed
   route, read the current private `/v1/internal/gateway/console/route-config`
   revision. Merge only the intended fields into `call_flow`. Commit with PUT,
   `expectedRevision`, the management session and secret grant, keeping
   existing secret paths via `secretPatches` with operation `keep`. Re-read
   on revision conflict. The two independent settings for OpenAI are shown
   together below.

```yaml
call_flow:
  responses_zstd: openai
  responses_ws_delta: openai
```

   Select `codex` instead only for an authorized, verified Codex backend
   with its selected account header. Use `"off"` to explicitly disable a
   feature. For unmanaged environments, the independently configurable
   `GATEWAY_RESPONSES_ZSTD_TARGETS` and `GATEWAY_RESPONSES_WS_DELTA_TARGETS`
   accept comma-separated targets. If both scopes are set they must agree.
   An environment value of `off` stops that feature on every route.
   `GATEWAY_RESPONSES_ZSTD_MIN_BYTES` defaults to 16,384. Leave the client on
   identity encoding unless its entire ingress path is proven. Compare actual
   upstream uploads, returned bytes, errors, incomplete data, cancellation,
   TTFT and CPU/RSS against a similar traffic mix before widening exposure.
   Keep cash-prepaid sessions on full input. Their reservation needs a known
   usage bound, so automatic WS deltas stay disabled for those sessions and
   explicit parent IDs still fail admission. Do not change the balance mode
   to enable a transport option. Monitor database deadlocks and errors in
   addition to HTTP status, since model health writes may finish after a stream.
   See the [isolated concurrency checks](../docs/responses-transport.md#中断记录与并发修复).

### Anonymous coding check for the protected origin

Use this check only when the reviewed public route is expected to return
a Gateway JSON 401 to an anonymous request. Replace the example hostname with
the authorized HTTPS hostname. The four small requests carry no key. The
client checks TLS and does not follow redirects or print response contents.
If another access layer blocks the probes, keep it in place. Validate with
the operator of that layer through its approved access flow. Matching status
codes alone cannot prove which hop decoded the body. Also check the effective
configuration and the counters on an authorized isolated fixture.

```bash
# Only in an authorized validation window. Requires Python and zstandard.
GATEWAY_HOST=gateway.example.com python3 - <<'PY'
from http.client import HTTPSConnection
import json, os, re, zstandard
host = os.environ["GATEWAY_HOST"]
if not re.fullmatch(r"[A-Za-z0-9.-]+", host):
    raise SystemExit("Set only the protected HTTPS hostname, without credentials or a path")
raw = json.dumps({"model": "synthetic", "instructions": "retain",
                  "input": [{"role": "user", "content": "test"}]}).encode()
compressed = zstandard.ZstdCompressor(level=1).compress(raw)
for path in ("/v1/responses", "/v1/responses/compact"):
    for encoding, body in (("identity", raw), ("zstd", compressed)):
        headers = {"Content-Type": "application/json"}
        if encoding == "zstd":
            headers["Content-Encoding"] = encoding
        conn = HTTPSConnection(host, timeout=15)
        try:
            conn.request("POST", path, body, headers)
            reply = conn.getresponse()
            print(path, encoding, reply.status)
            if reply.status != 401 or reply.headers.get_content_type() != "application/json":
                raise SystemExit("Stop and review ingress, access policy and Gateway privately")
        finally:
            conn.close()
PY
```

### 4. Roll back in dependency order

Stop new compressed client uploads first. Stop automatic deltas and upstream
compression through the same configuration owner, drain active turns and
reconnect with full context and explicit `previous_response_id: null` only
after checking the prior outcome. Never replay an ambiguous operation. Before
an older binary reads the configuration, remove the two new `call_flow` keys
entirely or restore the pre-change route revision via the authorized management
workflow. Older versions reject unknown flow fields, including values set to
off. **Inherit** removes the field and falls back to the process policy.
Check that policy first. Verify the saved document and propagation to every
worker. The [rollback test](../tools/perf/transport_rollback.py) exercises
this procedure on a disposable database with both binaries. If required, restore the backed-up
Nginx snippets and JS together, run `nginx -t` and reload only a changed edge.
Use SpringBok's conditional image update with the exact previous digest and
current verified receipt, keeping volumes, keys and database intact. If a
receipt is unknown, reconcile it before any further operation. Repeat health,
auth, limit and proxy checks. No traffic-table migration, volume deletion or
cache purge is needed. Retire the private dumps per local security policy.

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

The shipped template preserves the reviewed per-IP limits. Keep the existing
zone names and the address trust boundary on upgrades. Long-lived SSE and
WebSocket requests occupy capacity, shared behind a NAT. Nginx counts
concurrent HTTP/2 or HTTP/3 requests separately. One upgraded WebSocket uses
one HTTP handshake. Every create still goes through Gateway authentication,
route authorization, admission and settlement.

```nginx
# http context (reuse existing zones)
limit_conn_zone $binary_remote_addr zone=gateway_vps_gateway_api_conn:10m;
limit_req_zone $binary_remote_addr zone=gateway_vps_gateway_api_rps:10m rate=2000r/m;

# Gateway server context
limit_conn gateway_vps_gateway_api_conn 200;
limit_conn_status 429;
limit_req zone=gateway_vps_gateway_api_rps burst=333 nodelay;
limit_req_status 429;
```

The sustained rate is about 33.3 requests/second. `nodelay` admits the allowed
excess immediately. The 200-request ceiling still applies. These settings
describe admission only. Check worker/file-descriptor capacity, memory and
upstream limits before accepting load. Do not disable abuse protection to
conceal upstream 429s.

Validate the staged configuration using the isolated temp-directory procedure
above, reload Nginx gracefully, verify health/authentication and the
large-body gate below, and observe new edge rejection counts and resource
usage before increasing load. The example disables access logging. If local
diagnostics are necessary, sample briefly, rotate, restrict permissions and
use a fixed endpoint class plus `$status`, `$upstream_status`, `$request_time`,
`$request_length`, `$bytes_sent`, `$upstream_bytes_sent` and `$upstream_bytes_received`.
Avoid raw URLs, queries, headers, session IDs, credentials and bodies. An empty
upstream status helps identify an edge rejection. Nginx upstream counters
measure the local proxy hop. On WebSockets `$request_length` covers the HTTP
upgrade. Never add those counters to Gateway's external provider bytes.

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
