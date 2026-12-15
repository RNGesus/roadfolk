// Node 22+. Export the live world of an ?agent page as a `.rfworld` file: the bytes
// `sim::World::to_bytes` writes, the same world body a save slot holds. The player's save slots and
// localStorage are untouched. Load the file headlessly with crates/sim/tests/replay.rs.
import { mkdirSync, renameSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { readState } from "./game-state.mjs";

const USAGE = "Usage: node tools/export-save.mjs --session NAME --out PATH [--timeout ms]";
const SAVE = "window.roadfolk?.save ? window.roadfolk.save() : null";
const MAGIC = "RFWORLD";

export function exportArgs(args) {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: {
    session: { type: "string" }, out: { type: "string" }, timeout: { type: "string", default: "15000" },
  } });
  const timeout = Number(values.timeout);
  if (!values.session || !values.out || positionals.length || !Number.isSafeInteger(timeout) || timeout <= 0) {
    throw new Error(USAGE);
  }
  return { session: values.session, out: values.out, timeout };
}

// Check the page's answer and decode it; throws on anything that isn't a whole world save.
export function decodeSave(reply) {
  if (reply === null || reply === undefined) throw new Error("No roadfolk.save() on the page. Open Roadfolk with ?agent.");
  const { base64, size, tick, seed } = reply;
  if (typeof base64 !== "string" || !Number.isSafeInteger(size) || !Number.isSafeInteger(tick) ||
      typeof seed !== "string" || !/^\d+$/.test(seed)) {
    throw new Error("Unexpected reply from roadfolk.save()");
  }
  const bytes = Buffer.from(base64, "base64");
  if (bytes.length !== size) throw new Error(`Save is ${bytes.length} bytes, expected ${size}`);
  if (bytes.subarray(0, MAGIC.length).toString("latin1") !== MAGIC) throw new Error("Not a world save (no RFWORLD header)");
  return bytes;
}

export function exportSave({ session, out, timeout = 15000 }, run = readState, write = writeAtomically) {
  const reply = run(session, timeout, SAVE);
  const bytes = decodeSave(reply);
  write(out, bytes);
  const { tick, seed, buildings, roads, flags } = reply;
  return { path: out, tick, seed, size: bytes.length, buildings, roads, flags };
}

// agent-browser failures carry the page's message (e.g. the 10 s frame timeout) in JSON on stdout.
export function browserError(error) {
  try { return JSON.parse(error.stdout).error || ""; } catch { return ""; }
}

function writeAtomically(path, bytes) {
  mkdirSync(dirname(path), { recursive: true });
  const tmp = `${path}.tmp`;
  writeFileSync(tmp, bytes);
  renameSync(tmp, path);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    console.log(JSON.stringify(exportSave(exportArgs(process.argv.slice(2)))));
  } catch (error) {
    console.error(browserError(error) || error.message);
    process.exitCode = 1;
  }
}
