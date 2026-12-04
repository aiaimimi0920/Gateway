// The operator chooses the run directory; upstream data only enters JSON fields.
import { mkdir, realpath, writeFile } from "node:fs/promises";
import path from "node:path";

export async function createDiagnosticDirectory(directory) {
  const parent = path.dirname(directory);
  await mkdir(parent, { recursive: true, mode: 0o700 });
  const resolved = await realpath(parent);
  const same = process.platform === "win32" ? resolved.toLowerCase() === parent.toLowerCase() : resolved === parent;
  if (!same) throw new Error("Diagnostic output parent cannot be a link");
  await mkdir(directory, { mode: 0o700 });
}

export function writeDiagnosticJson(filePath, value) {
  return writeFile(filePath, `${JSON.stringify(value, null, 2)}\n`, {
    encoding: "utf8", flag: "wx", mode: 0o600,
  });
}
