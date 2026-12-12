/** Bundled binaries resolve relative to this module, never the caller's cwd. */
import { lstatSync, realpathSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

function isFile(value) {
  try { return path.isAbsolute(value) && statSync(value).isFile(); } catch { return false; }
}

// Desktop deployments select only the packaged file. A link or junction in
// the runtime directory must not redirect a managed launch to another install.
export function bundledExecutable(name, missingCode) {
  const target = fileURLToPath(new URL(`./runtime/${name}`, import.meta.url));
  try {
    const stat = lstatSync(target);
    if (stat.isFile() && stat.nlink === 1 && path.relative(target, realpathSync.native(target)) === "") {
      return target;
    }
  } catch {
    // Keep host paths and OS errors out of the public response.
  }
  throw new Error(missingCode);
}

export function runtimeExecutable(name, configured, missingCode, options = {}) {
  if (configured != null) {
    if (typeof configured !== "string" || !isFile(configured)) throw new Error(missingCode);
    return configured;
  }
  const root = options.root ?? fileURLToPath(new URL("./runtime/", import.meta.url));
  const bundled = path.join(root, name);
  if (isFile(bundled)) return bundled;
  // PATH is host configuration, not request input. Never resolve its relative/cwd entries.
  for (const entry of (options.searchPath ?? "").split(path.delimiter)) {
    const directory = entry.replace(/^"|"$/g, "");
    if (!path.isAbsolute(directory)) continue;
    const candidate = path.join(directory, name);
    if (isFile(candidate)) return candidate;
  }
  throw new Error(missingCode);
}
