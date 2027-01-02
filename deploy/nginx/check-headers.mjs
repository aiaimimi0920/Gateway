// Offline checks for the same ES module imported by Nginx (no server or keys).
import assert from "node:assert/strict";
import fs from "node:fs";
import edge from "./gateway-commandcode-zdr.js";

function check(rawHeadersIn, zdr, id, invalid) {
    const request = { rawHeadersIn };
    assert.equal(edge.header(request), zdr);
    assert.equal(edge.session_id(request), id);
    assert.equal(edge.session_invalid(request), invalid ? "1" : "0");
}

check([], "", "", false);
for (const raw of [null, {}, "abc", 1, [null], [[]], ["xy"], [[1, "x"]],
    [["session_id", 1]], [["a", "b", "c"]], [["", "x"]]]) {
    check(raw, "invalid", "", true);
}
const broken = { get rawHeadersIn() { throw new Error("unavailable"); } };
assert.equal(edge.header(broken), "invalid");
assert.equal(edge.session_invalid(broken), "1");
assert.equal(edge.session_id(broken), "");

for (const value of ["invalid", "INVALID", "0", "a:b", "a".repeat(1024)]) {
    check([["Session_Id", value], ["SESSION-ID", value]], "", value, false);
    check([["Session-ID", value]], "", value, false);
    check([["SESSION_id", value]], "", value, false);
}
for (const value of ["", "a".repeat(1025), "é", "a\t", "a\r", "a\n", "a\x7f"]) {
    check([["session-id", value]], "", "", true);
}
check([["session-id", "a"], ["session_id", "A"]], "", "", true);
for (const name of ["session-id", "session_id"]) {
    check([[name, "a"], [name.toUpperCase(), "a"]], "", "", true);
}
check([["X-Cmd-Zdr", "1"], ["session_id", "id"]], "1", "id", false);
for (const value of ["", "0", "1, 1", " 1", "1 "]) {
    check([["x-cmd-zdr", value]], "invalid", "", false);
}
for (const name of ["x-cmd-zdr", "x-api-key", "authorization", "x-goog-api-key",
    "content-type", "content-encoding", "upgrade", "sec-websocket-key", "sec-websocket-version"]) {
    check([[name, "1"], [name.toUpperCase(), "1"]], "invalid", "", false);
}
check([["Content-Encoding", "zstd"]], "", "", false);
check([["Content-Encoding", ""]], "invalid", "", false);
for (const name of ["X_Cmd_Zdr", "X_Api-Key", "Thread_Id", "Sec_WebSocket_Key", "Content_Type"]) {
    check([[name, "1"]], "invalid", "", true);
}

// Verify every hyphenated `$http_*` variable referenced in the Nginx template is protected.
const confText = [
    new URL("./gateway-vps.conf", import.meta.url),
    new URL("./gateway-api-headers.conf", import.meta.url),
].map((u) => fs.readFileSync(u, "utf8")).join("\n");
for (const match of confText.matchAll(/\$http_([a-z0-9_]+)/g)) {
    const rawVar = match[1];
    if (rawVar.includes("_") && rawVar !== "session_id") {
        check([[rawVar, "1"]], "invalid", "", true);
    }
}

// Unrelated third-party/CDN underscore headers must not trigger false-positive 400s
// (`proxy_pass_request_headers off;` drops them safely at the proxy layer).
for (const harmless of ["x_trace_tag", "client_version", "cf_connecting_ip", "x_real_ip", "sec_ch_ua"]) {
    check([[harmless, "v1"], ["session_id", "sess-ok"]], "", "sess-ok", false);
}
console.log("PASS: raw header shape, session aliases, ZDR, collision guard, and benign underscore tolerance");
