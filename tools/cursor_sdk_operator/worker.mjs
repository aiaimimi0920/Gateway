import { readdirSync, existsSync } from "node:fs";
import { join } from "node:path";
import { inspectAccount } from "./metadata.mjs";

// stdout/stderr are not evidence channels. Only our bounded markers use the
// parent pipe, which also delivers one browser URL in memory, never to a log.
const write = process.stdout.write.bind(process.stdout);
const emit = (type, value) => write(JSON.stringify({ type, value }) + "\n");
process.stdout.write = process.stderr.write = () => true;
let result = "worker_failed";
try {
  const cwd = process.cwd();
  if (process.platform !== "win32" || !process.permission ||
      process.permission.has("child") || process.permission.has("worker") ||
      process.permission.has("fs.read", process.env.SystemRoot) ||
      process.permission.has("fs.write", cwd) || readdirSync(cwd).length ||
      !process.env.USERPROFILE || existsSync(join(process.env.USERPROFILE, ".cursor", "sdk", "auth.json")))
    throw new Error("fixture boundary");
  const { Cursor, InMemoryCredentialStore, getDefaultSdkAuthPath } = await import("@cursor/sdk");
  const status = await Cursor.auth.status({ store: new InMemoryCredentialStore() });
  if (getDefaultSdkAuthPath() !== join(process.env.USERPROFILE, ".cursor", "sdk", "auth.json") ||
      status.status !== "logged-out") throw new Error("unexpected profile");
  if (process.argv[2] === "check") result = "isolated_sdk_loaded";
  else if (process.argv[2] === "authorize") {
    result = await inspectAccount(Cursor, url => emit("browser", url),
      value => emit("marker", value), AbortSignal.timeout(12 * 60_000));
  }
} catch { /* Fail closed without logging SDK errors. */ }
emit("terminal", result);
process.exitCode = ["isolated_sdk_loaded", "auto_not_listed", "auto_listed_billing_unverified"].includes(result) ? 0 : 1;
