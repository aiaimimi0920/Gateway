// $http_* folds hyphens and underscores together. Reject underscore spellings
// that collide with allowlisted protocol headers, while letting
// `proxy_pass_request_headers off;` silently drop unrelated third-party headers.
var PROTECTED_HYPHEN_HEADERS = {
    "anthropic-beta": true,
    "anthropic-version": true,
    "content-type": true,
    "content-encoding": true,
    "openai-beta": true,
    "sec-websocket-key": true,
    "sec-websocket-version": true,
    "thread-id": true,
    "user-agent": true,
    "x-affinity": true,
    "x-agent-intent": true,
    "x-agent-purpose": true,
    "x-agent-type": true,
    "x-api-key": true,
    "x-app": true,
    "x-b3-sampled": true,
    "x-b3-spanid": true,
    "x-b3-traceid": true,
    "x-claude-code-session-id": true,
    "x-client-request-id": true,
    "x-cmd-zdr": true,
    "x-codebuddy-request": true,
    "x-codex-beta-features": true,
    "x-codex-parent-thread-id": true,
    "x-codex-routing-hint": true,
    "x-codex-turn-metadata": true,
    "x-codex-turn-state": true,
    "x-codex-window-id": true,
    "x-compaction": true,
    "x-context-compacted": true,
    "x-conversation-id": true,
    "x-conversation-message-id": true,
    "x-conversation-request-id": true,
    "x-goog-api-key": true,
    "x-http-session-id": true,
    "x-ide-type": true,
    "x-openai-internal-codex-residency": true,
    "x-openai-internal-codex-responses-lite": true,
    "x-openai-memgen-request": true,
    "x-openai-subagent": true,
    "x-opencode-client": true,
    "x-opencode-parent-session-id": true,
    "x-opencode-project": true,
    "x-opencode-session": true,
    "x-opencode-session-id": true,
    "x-parent-conversation-id": true,
    "x-private-data": true,
    "x-project-id": true,
    "x-request-id": true,
    "x-root-request-id": true,
    "x-session-affinity": true,
    "x-session-id": true,
    "x-stainless-arch": true,
    "x-stainless-lang": true,
    "x-stainless-os": true,
    "x-stainless-package-version": true,
    "x-stainless-retry-count": true,
    "x-stainless-runtime": true,
    "x-stainless-runtime-version": true,
    "x-stainless-timeout": true,
    "x-task-id": true,
    "x-trace-id": true
};

function rawHeaders(r) {
    var raw = r.rawHeadersIn;
    if (!Array.isArray(raw)) return null;
    for (var i = 0; i < raw.length; i++) {
        var pair = raw[i];
        if (!Array.isArray(pair) || pair.length !== 2 ||
            typeof pair[0] !== "string" || !pair[0] ||
            typeof pair[1] !== "string") return null;
        if (pair[0].indexOf("_") !== -1) {
            var lower = pair[0].toLowerCase();
            if (lower !== "session_id" && PROTECTED_HYPHEN_HEADERS[lower.replace(/_/g, "-")]) {
                return null;
            }
        }
    }
    return raw;
}

function header(r) {
    try {
        var raw = rawHeaders(r);
        if (!raw) return "invalid";
        var seen = {};
        var zdr = "";
        for (var i = 0; i < raw.length; i++) {
            var name = raw[i][0].toLowerCase();
            if (/^(authorization|x-api-key|x-goog-api-key|content-type|content-encoding|upgrade|sec-websocket-key|sec-websocket-version|x-cmd-zdr)$/.test(name)) {
                if (seen[name]) return "invalid";
                seen[name] = true;
            }
            if (name === "content-encoding" && !raw[i][1].trim()) return "invalid";
            if (name === "x-cmd-zdr") {
                if (raw[i][1] !== "1") return "invalid";
                zdr = "1";
            }
        }
        return zdr;
    } catch (e) {
        return "invalid";
    }
}

function validSessionValue(v) {
    if (typeof v !== "string" || v.length === 0 || v.length > 1024) return false;
    return !/[^\x20-\x7e]/.test(v);
}

// null is distinct from every legal ID, including "invalid" and "0".
function session(r) {
    try {
        var raw = rawHeaders(r);
        if (!raw) return null;
        var hyphen = false;
        var underscore = false;
        var value = "";
        for (var i = 0; i < raw.length; i++) {
            var name = raw[i][0].toLowerCase();
            if (name === "session-id") {
                if (hyphen) return null;
                hyphen = true;
            } else if (name === "session_id") {
                if (underscore) return null;
                underscore = true;
            } else continue;
            if (!validSessionValue(raw[i][1]) || (value && value !== raw[i][1])) return null;
            value = raw[i][1];
        }
        return value;
    } catch (e) {
        return null;
    }
}

function session_id(r) {
    return session(r) || "";
}

function session_invalid(r) {
    return session(r) === null ? "1" : "0";
}

export default {header, session_id, session_invalid};
