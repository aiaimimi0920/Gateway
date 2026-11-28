// Opt-in only: the Python launcher supplies the public SDK bundle in a networkless test root.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";

if (process.platform !== "linux" || process.getuid() !== 65532 || process.cwd() !== "/work" ||
    process.env.HOME !== "/home" || process.env.GATEWAY_CURSOR_SDK_OFFLINE !== "1" ||
    Object.keys(process.env).some(k => !["HOME", "PATH", "TMPDIR", "LANG", "GATEWAY_CURSOR_SDK_OFFLINE"].includes(k)) ||
    readdirSync("/home").length || readdirSync("/work").length ||
    !/^CapBnd:\s*0+$/m.test(readFileSync("/proc/self/status", "utf8")) ||
    readFileSync("/proc/net/route", "utf8").trim().split("\n").length !== 1) {
  throw new Error("Use probe-cursor-sdk-offline.py");
}
const { Agent, ConfigurationError, Cursor, InMemoryCredentialStore, createFileSystemTools,
  emptyFs, readOnlyFs, tempFs } = await import("@cursor/sdk");
let checks = 0;
function passed(name) {
  checks++;
  console.log(JSON.stringify({ passed: name }));
}

// This store starts empty; it is never populated, and neither login nor logout is called.
const status = await Cursor.auth.status({ store: new InMemoryCredentialStore() });
assert.deepEqual(status, { status: "logged-out" });
passed("empty_sdk_store_reports_logged_out");

// The SDK exposes these native file functions independently of an Agent or model turn.
const writable = tempFs({ "/repo/input.txt": "SDK_MEMORY_ONLY" });
const tree = readOnlyFs(writable);
const tools = createFileSystemTools(tree, { workspace: "/repo" });
const read = path => tools.Read.execute({ path, limit: 20 });
const contents = async () => {
  const call = await read("input.txt");
  assert.equal(call.result?.status, "success");
  return call.result.value.content;
};
const before = await contents();
assert.match(before, /SDK_MEMORY_ONLY/);
passed("explicit_memory_tree_read");

assert.ok(existsSync("/control/host-only.txt")); // Real file in the disposable test root only.
const outside = await read("/control/host-only.txt");
assert.equal(outside.result?.status, "error");
assert.ok(!JSON.stringify(outside).includes("SDK_OUTSIDE_MARKER"));
passed("file_tool_does_not_fall_back_to_process_filesystem");

const writeArgs = { path: "/repo/other.txt", contents: "SDK_WRITE_CONTROL" };
const writableTools = createFileSystemTools(writable, { workspace: "/repo" });
const control = await writableTools.Write.execute(writeArgs);
assert.equal(control.result?.status, "success");
assert.match((await read("other.txt")).result?.value?.content, /SDK_WRITE_CONTROL/);
const write = await tools.Write.execute({ ...writeArgs, path: "/repo/input.txt" });
assert.equal(write.result?.status, "error");
assert.equal(await contents(), before);
passed("read_only_tree_rejects_write");

// Test the actual entry point with an empty HOME, no env key, and no network route.
// Creating the local handle is not proof of authentication or model availability.
const options = () => ({ model: { id: "auto" }, tools: [],
  local: { cwd: "/work", settingSources: [], fs: readOnlyFs(emptyFs()) } });
// Invalid host-tool policy must fail on configuration, not on an eventual network failure.
await assert.rejects(async () => {
  const unexpected = await Agent.create({ ...options(), tools: ["shell"] });
  unexpected.close();
}, ConfigurationError);
passed("virtual_tree_rejects_explicit_host_shell");
const agent = await Agent.create(options());
try {
  assert.ok(typeof agent.agentId === "string" && agent.agentId.length > 0);
  passed("unauthenticated_local_text_only_handle_created");
  const run = await agent.send("Return only the value of 17 times 19.");
  assert.equal(run.agentId, agent.agentId);
  const observation = { messages: 0, initToolCount: null };
  for await (const e of run.stream()) {
    assert.ok(++observation.messages <= 64);
    if (e.type === "system" && e.subtype === "init" && e.tools !== undefined) {
      assert.deepEqual(e.tools, []);
      observation.initToolCount = e.tools.length;
    }
    assert.ok(!["tool_call", "request", "task"].includes(e.type));
    if (e.type === "assistant") assert.deepEqual(e.message.content.filter(c => c.type === "tool_use"), []);
  }
  const outcome = await run.wait();
  assert.equal(outcome.status, "error");
  assert.ok(!outcome.result);
  passed("offline_fixed_run_ends_in_error_without_tool_activity_or_result");
  // No guessed HTTP status, paid/free determination or auth failure from an untyped error.
  console.log(JSON.stringify({ ...observation, terminal: outcome.status,
    typedErrorCodePresent: typeof outcome.error?.code === "string" }));
} finally {
  agent.close();
}
console.log(JSON.stringify({ checks, remoteModelCalls: 0 }));
