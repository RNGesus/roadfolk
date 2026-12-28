// The version travels with the renderer, even for an offline/static build.
// No second network fetch can accidentally identify a later deployment.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const dir = new URL("../../web/gpu/", import.meta.url);
export function cacheVersion() {
  const digest = createHash("sha256");
  for (const name of readdirSync(dir).sort()) {
    if (!name.endsWith(".js") || name === "version.js") continue;
    digest.update(name + "\0").update(readFileSync(new URL(name, dir))).update("\0");
  }
  return digest.digest("hex");
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  writeFileSync(new URL("version.js", dir), "// Regenerate with node tools/webgpu/cache-version.mjs\n" +
    'export const rendererVersion = "' + cacheVersion() + '";\n');
}
