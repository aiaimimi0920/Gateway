import fs from "node:fs";
import { fileURLToPath } from "node:url";

function scratch(relative) {
  const directory = fileURLToPath(new URL(relative, import.meta.url));
  fs.mkdirSync(directory, { recursive: true });
  const actual = fs.realpathSync(directory);
  const normalize = process.platform === "win32" ? (p) => p.toLowerCase() : (p) => p;
  if (normalize(actual) !== normalize(directory)) {
    throw new Error(`Scratch root must not use a linked path: ${directory}`);
  }
  return actual;
}

export const repoScratch = () => scratch("../.tmp");
// Real coding clients must not inherit the Gateway checkout's agent config or Git root.
export const clientScratch = () => scratch("../../.tmp/Gateway");
