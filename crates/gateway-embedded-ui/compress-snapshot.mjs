// Only consume the validated, detached raw snapshot. The returned list is the
// complete embed manifest: stale files in OUT_DIR never become addressable.
import { readdir, readFile, mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { brotliCompressSync, constants } from "node:zlib";

const [raw, output] = process.argv.slice(2);
const paths = [];
async function visit(relative) {
  for (const entry of await readdir(path.join(raw, relative), { withFileTypes: true })) {
    const key = path.posix.join(relative, entry.name);
    if (entry.isDirectory()) await visit(key);
    else if (entry.isFile() && /\.(js|css|svg|json|wasm)$/i.test(key)) {
      const bytes = await readFile(path.join(raw, key));
      const compressed = brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 7 } });
      if (compressed.length >= bytes.length) continue;
      const target = path.join(output, key + ".br");
      await mkdir(path.dirname(target), { recursive: true });
      await writeFile(target, compressed);
      paths.push(key);
    }
  }
}
await visit("");
process.stdout.write(JSON.stringify(paths.sort()));
