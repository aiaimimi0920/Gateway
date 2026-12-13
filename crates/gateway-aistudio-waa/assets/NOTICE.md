# Third-party notice

The files under `upstream/` and the reference header `mozjs.h` come from the
AIStudio2API project (MIT, see `AIStudio2API-LICENSE`), package
`internal/waa`, pinned revision `9b694a6b7c6439db1767a577994dfcc87a3cf588`.

| File | Upstream origin |
| --- | --- |
| `upstream/dom/*.js` | `internal/waa/dom.js` (modularized into 6 subsystem files under Gateway's ≤500 effective-line policy) |
| `upstream/smhost.js` | `internal/waa/smhost.js` (register image callbacks only after native admission) |
| `upstream/firefox152.json.gz` | `internal/waa/firefox152.json.gz` (verbatim) |
| `upstream/realm-host.js` | `hostJavaScript` raw string in `internal/waa/host.go` |
| `upstream/prompt.js` | `promptScript` raw string in `internal/waa/runtime.go` |
| `upstream/clear-prompt.js` | `clearPromptScript` raw string in `internal/waa/runtime.go` |
| `upstream/helpers.js` | `helperScript` raw string in `internal/waa/runtime.go` |
| `mozjs.h` | `internal/waa/mozjs/mozjs.h` (reference for `src/ffi.rs`) |

Each host function exposed to page scripts is explicitly marked with
`markNative` (`function <name>() {\n    [native code]\n}`), so `Function.prototype.toString`
does not depend on host file whitespace.

`mozjs.cpp` (the C++ shim implementing `mozjs.h`) is **not** part of Gateway.
It is compiled together with SpiderMonkey in the external
`aiaimimi0920/spidermonkey-msvc-static` repository, which publishes the
`aistudio_mozjs_shim`, `js_static` and `jsrust` static libraries consumed by
`build.rs` through `spidermonkey.lock.json`.
