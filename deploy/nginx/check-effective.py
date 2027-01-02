#!/usr/bin/env python3
"""Read nginx -T from stdin. Emit only fixed checks for the Gateway TLS site.

Never open includes from disk or print a line, path, host or value from the dump.
Scope: the reviewed exact-location/map/include layouts. This is a conservative
drift alarm, not an Nginx interpreter, syntax check, or substitute for live probes.
"""
import argparse
import fnmatch
import json
import posixpath
import re
import shlex
import sys


def tokens(text):
    parser = shlex.shlex(text, posix=True, punctuation_chars="{};")
    parser.whitespace_split = True
    for token in parser:
        if token and all(c in "{};" for c in token):
            yield from token
        else:
            yield token


def parse(text):
    # nginx -T emits each file once, including a snippet used in many locations.
    parts = re.split(r"(?m)^# configuration file (.+):\r?$", text)
    if len(parts) < 3 or len(parts) > 8193:
        raise ValueError()
    files = {posixpath.normpath(p): data for p, data in zip(parts[1::2], parts[2::2])}
    prefix = posixpath.dirname(parts[1])
    remaining = 200000
    cache = {}

    def expand(path, depth):
        if path not in cache:
            cache[path] = block(iter(tokens(files[path])), depth + 1, False)
        return cache[path]

    def block(source, depth, nested):
        nonlocal remaining
        if depth > 64:
            raise ValueError()
        entries, args = [], []
        for token in source:
            if token == "}":
                if args or not nested:
                    raise ValueError()
                return entries
            if token not in (";", "{"):
                args.append(token)
                continue
            if not args:
                raise ValueError()
            name, *values = args
            args = []
            if name == "include":
                pattern = posixpath.normpath(posixpath.join(prefix, values[0]))
                matches = [p for p in files if p.count("/") == pattern.count("/")
                           and fnmatch.fnmatchcase(p, pattern)]
                if not matches and not any(c in pattern for c in "*?["):
                    raise ValueError()
                for path in sorted(matches):
                    child = expand(path, depth)
                    remaining -= len(child)
                    if remaining < 0:
                        raise ValueError()
                    entries.extend(child)
            else:
                child = block(source, depth + 1, True) if token == "{" else []
                entries.append((name, values, child))
        if nested or args:
            raise ValueError()
        return entries

    return expand(posixpath.normpath(parts[1]), 0)


def entries(block, name):
    return [(args, children) for key, args, children in block if key == name]


def inherited(levels, name):
    for scope in reversed(levels):
        values = [args for args, _ in entries(scope, name)]
        if values:
            return values
    return []


def exact(server, path):
    matches = [child for args, child in entries(server, "location") if args == ["=", path]]
    return matches[0] if len(matches) == 1 else None


def guards(loc, status):
    return [args for args, block in entries(loc, "if")
            if block == [("return", [str(status)], [])]]


DIRECT = frozenset("""
    authorization x-api-key accept anthropic-version x-http-session-id x-session-id
    x-session-affinity x-client-request-id user-agent x-task-id x-request-id traceparent
    tracestate x-opencode-client x-opencode-project x-opencode-session-id
    x-opencode-parent-session-id x-opencode-session b3 x-affinity anthropic-beta x-ide-type
    x-codebuddy-request x-parent-conversation-id x-compaction x-context-compacted
    x-conversation-id x-agent-intent x-agent-purpose x-private-data x-conversation-message-id
    x-conversation-request-id x-root-request-id x-agent-type x-b3-traceid x-b3-spanid
    x-b3-sampled x-trace-id thread-id x-codex-window-id x-codex-turn-state x-codex-routing-hint
    x-codex-turn-metadata originator openai-beta x-codex-beta-features x-codex-parent-thread-id
    x-openai-subagent x-openai-internal-codex-residency x-openai-internal-codex-responses-lite
    x-openai-memgen-request
""".split())


def reviewed_headers(args, create):
    pairs = {item[0].lower(): item[1] for item in args if len(item) == 2}
    fixed = {"host": "$host", "x-forwarded-proto": "https", "content-type": "$content_type"}
    conditional = {"session-id", "connection"}
    if create:
        conditional.update(("upgrade", "sec-websocket-key", "sec-websocket-version", "x-cmd-zdr"))
    # Content-Encoding has a dedicated check so an old deployment can isolate
    # the two missing declarations from any independent header regressions.
    return (len(args) == len(pairs) and pairs.keys() - {"content-encoding"} == DIRECT | fixed.keys() | conditional
            and all(pairs[k] == v for k, v in fixed.items())
            and all(pairs[k] == "$http_" + k.replace("-", "_") for k in DIRECT))


def command_guard(server, js, maps, cmd):
    if not js.get(cmd, "").endswith(".header"):
        return False
    expected = {"default": ["1"], "~:$": ["0"], "post:/v1/responses:1": ["0"],
                "post:/v1/systemone:1": ["0"]}
    return any(["(" + key + ")"] in guards(server, 400) for key, policy in maps.items()
               if policy == ("$request_method:$uri:" + cmd, expected))


def other_sockets(server):
    # These are independently protected endpoints, not Responses aliases.
    # A site can omit them. If enabled they need the internal auth subrequest.
    paths = ["/v1/realtime", *(f"/ws/google.ai.generativelanguage.v1{ver}.GenerativeService/BidiGenerateContent"
                                for ver in ("alpha", "beta"))]
    for path in paths:
        loc = exact(server, path)
        if loc is None:
            continue
        auth = inherited([loc], "auth_request")
        if auth not in ([["/__neuro_ws_auth"]], [["/__gateway_vps_ws_auth"]]):
            return False
        check = exact(server, auth[0][0])
        if not check or entries(check, "internal") != [([], [])]:
            return False
        upstream = inherited([check], "proxy_pass")
        if (len(upstream) != 1 or len(upstream[0]) != 1
                or not re.fullmatch(r"https?://[^/?#]+/v1/models", upstream[0][0])
                or inherited([check], "proxy_pass_request_body") != [["off"]]
                or inherited([check], "proxy_pass_request_headers") != [["off"]]):
            return False
    return True


def bounded_logs(http, scopes):
    logs = inherited(scopes, "access_log")
    if logs == [["off"]]:
        return True
    formats = {args[0]: " ".join(args[1:]) for args, _ in entries(http, "log_format") if args}
    allowed = {"status", "upstream_status", "request_time", "request_length", "bytes_sent",
               "upstream_bytes_sent", "upstream_bytes_received", "upstream_response_time"}
    # Unknown variables, the built-in combined format, nested maps and custom
    # labels need private review. Never copy their contents into the report.
    for log in logs:
        if len(log) < 2 or log[1] not in formats or "$" in log[0]:
            return False
        template = formats[log[1]]
        names = re.findall(r"\$([a-zA-Z0-9_]+)", template)
        if not names or len(names) != template.count("$") or not set(names) <= allowed:
            return False
    return bool(logs)


def validated_upgrade(maps, variable):
    source, routes = maps.get(variable, ("", {}))
    parts = source.split(":")
    if len(parts) != 5 or parts[:3] != ["$request_method", "$uri", "$http_upgrade"]:
        return False
    expected = "~*^GET:/v1/responses:websocket:1:1$"
    allowed = {expected, "~*^GET:/v1/realtime:websocket:1:1$",
               "~*^GET:/ws/google[.]ai[.]generativelanguage[.]v1(alpha|beta)[.]"
               "GenerativeService/BidiGenerateContent:websocket:1:1$"}
    return (routes.get("default") == [""] and routes.get(expected) == ["websocket"]
            and all(k in allowed and v == ["websocket"] for k, v in routes.items() if k != "default")
            and maps.get(parts[3]) == ("$http_connection",
                {"default": ["0"], r"~*(^|,)[\x20\t]*upgrade[\x20\t]*(,|$)": ["1"]})
            and maps.get(parts[4]) == ("$server_protocol:$http_sec_websocket_version:$http_sec_websocket_key",
                {"default": ["0"], "~^HTTP/1[.]1:[0-9]{1,3}:[A-Za-z0-9+/=]{4,128}$": ["1"]}))


def inspect(text, site=None):
    [(_, http)] = entries(parse(text), "http")
    targets = [server for _, server in entries(http, "server")
               if exact(server, "/v1/responses") is not None
               and (not site or any(site in names for names, _ in entries(server, "server_name")))]
    [server] = targets
    maps = {args[1]: (args[0], {(key if key.startswith("~") else key.lower()): values for key, values, _ in child})
            for args, child in entries(http, "map") if len(args) == 2}
    js = {args[0]: args[1] for args, _ in entries(http, "js_set") if len(args) == 2}
    rates = {args[1].split(":", 1)[0] for args, _ in entries(http, "limit_req_zone")
             if len(args) >= 3 and args[0] == "$binary_remote_addr" and "rate=2000r/m" in args}
    connections = {args[1].split(":", 1)[0].removeprefix("zone=")
                   for args, _ in entries(http, "limit_conn_zone")
                   if len(args) >= 2 and args[0] == "$binary_remote_addr"}
    checks = {
        "default32MiB": inherited([http, server], "client_max_body_size") == [["32m"]],
        "underscoreHeaders": inherited([http, server], "underscores_in_headers") == [["on"]],
        "tls": any("ssl" in args for args, _ in entries(server, "listen")),
        "closedRoot": any(args == ["/"] and entries(child, "return") == [(["404"], [])]
                          for args, child in entries(server, "location")),
        "otherSocketAuth": other_sockets(server),
    }
    for path in ["/v1/responses", "/v1/responses/compact"]:
        loc = exact(server, path)
        if not loc:
            raise ValueError()
        scopes = [http, server, loc]

        def values(name):
            return inherited(scopes, name)

        def header(name):
            items = [args[1] for args in values("proxy_set_header")
                     if len(args) == 2 and args[0].lower() == name]
            return items[0] if len(items) == 1 else None

        def mapped(name):
            return maps.get(header(name), ("", {}))

        rate = values("limit_req")
        conn = values("limit_conn")
        encoding = mapped("content-encoding")
        upstream = values("proxy_pass")
        session = js.get(header("session-id"), "")
        connection, choices = mapped("connection")
        fields = {
            "perIp2000PerMinBurst333": len(rate) == 1 and len(rate[0]) == 3
                and "burst=333" in rate[0] and "nodelay" in rate[0] and bool(rates.intersection(rate[0])),
            "perIp200Connections": len(conn) == 1 and len(conn[0]) == 2
                and conn[0][0] in connections and conn[0][1] == "200",
            "reject429": values("limit_conn_status") == values("limit_req_status") == [["429"]]
                and all(values(name) in ([], [["off"]]) for name in ("limit_req_dry_run", "limit_conn_dry_run")),
            "body128MiB": values("client_max_body_size") == [["128m"]],
            "http11": values("proxy_http_version") == [["1.1"]],
            "noResponseBuffer": values("proxy_buffering") == [["off"]],
            "timeouts360s": values("proxy_read_timeout") == values("proxy_send_timeout") == [["360s"]],
            "noProxyReplay": values("proxy_next_upstream") == [["off"]],
            "noCacheOrInterception": values("proxy_cache") == values("proxy_intercept_errors") == [["off"]],
            "exactPath": len(upstream) == 1 and len(upstream[0]) == 1
                and re.fullmatch(r"https?://[^/?#]+" + re.escape(path), upstream[0][0]) is not None
                and not any(values(k) for k in ("proxy_set_body", "proxy_method", "rewrite"))
                and values("proxy_pass_request_body") in ([], [["on"]]),
            "allowlist": values("proxy_pass_request_headers") == [["off"]]
                and ["Set-Cookie"] in values("proxy_hide_header")
                and reviewed_headers(values("proxy_set_header"), path == "/v1/responses"),
            "accessLog": bounded_logs(http, scopes),
            "authAndJson": header("authorization") == "$http_authorization"
                and header("x-api-key") == "$http_x_api_key" and header("content-type") == "$content_type"
                and header("accept") == "$http_accept",
            "session": session.endswith(".session_id")
                and any(["(" + key + ")"] in guards(loc, 400) for key, handler in js.items()
                        if handler == session.removesuffix(".session_id") + ".session_invalid")
                and all(header(k) == "$http_" + k.replace("-", "_") for k in
                        ("thread-id", "x-codex-window-id", "x-codex-parent-thread-id", "x-codex-turn-state",
                         "x-codex-turn-metadata", "x-codex-routing-hint", "openai-beta")),
            "postEncoding": encoding == ("$request_method", {"post": ["$http_content_encoding"], "default": [""]}),
            "conditionalConnection": validated_upgrade(maps, connection)
                and set(choices) == {"default", "websocket"} and choices.get("default") in (["close"], [""])
                and choices.get("websocket") in (["Upgrade"], ["upgrade"]),
        }
        if path == "/v1/responses":
            fields["rawHeaderGuard"] = command_guard(server, js, maps, header("x-cmd-zdr"))
            fields["methods"] = any(["(" + key + ")"] in guards(loc, 405) for key, policy in maps.items()
                                    if policy == ("$request_method:" + connection,
                                                  {"default": ["1"], "post:": ["0"], "get:websocket": ["0"]}))
            fields["conditionalUpgrade"] = (
                connection == header("upgrade")
                and all(mapped("sec-websocket-" + name) == (connection,
                    {"default": [""], "websocket": ["$http_sec_websocket_" + name]}) for name in ("key", "version"))
            )
        else:
            fields["methods"] = ["($request_method", "!=", "POST)"] in guards(loc, 405)
            fields["noUpgrade"] = not any(args[0].lower() in {"upgrade", "sec-websocket-key", "sec-websocket-version"}
                                         for args in values("proxy_set_header"))
        for key, passed in fields.items():
            checks[path + " " + key] = bool(passed)
        # Both values are supported. Surface a change for operator review.
        buffering = values("proxy_request_buffering")
        checks[path + " requestBuffering"] = "on" if buffering in ([], [["on"]]) else (
            "off" if buffering == [["off"]] else False)
    return checks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server-name", help="Select one exact server_name if there are multiple Gateway sites")
    args = parser.parse_args()
    try:
        raw = sys.stdin.buffer.read(16 * 1024 * 1024 + 1)
        if len(raw) > 16 * 1024 * 1024:
            raise ValueError()
        checks = inspect(raw.decode("utf-8"), args.server_name)
    except (ValueError, KeyError, IndexError, RecursionError, OSError):
        parser.error("Cannot isolate one supported Gateway site. Inspect the dump privately on the host.")
    print(json.dumps(checks, sort_keys=True, indent=2))
    return 0 if all(checks.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
