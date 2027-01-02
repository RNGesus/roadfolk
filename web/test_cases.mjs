// Select before building either Wasm module or launching any workers.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Worker } from "node:worker_threads";

const root = fileURLToPath(new URL("..", import.meta.url));
const games = {
  "play": { name: "play" },
  "protectedSlots": { name: "protectedSlots" },
  "deviceLoss": { name: "deviceLoss" },
  "sampling": { name: "sampling" },
  "tune": { name: "tune" },
  "walkCapture": { name: "walkCapture" },
  "demolition": { name: "demolition" },
  "prospecting": { name: "prospecting" },
  "draft": { name: "draft" },
  "tofu": { name: "tofu" },
  "capture:dig": { name: "capture", search: "?seed=7&dig-stage=3,4&look-at=56,44&zoom=3" },
  "lineup:dig": { name: "lineup", search: "?lineup&kinds=DigSite&zoom=5", wanted: [] },
  "lineup:harbour": { name: "lineup", search: "?lineup&kinds=Harbour&zoom=5", wanted: [] },
  "lineup:tofu": { name: "lineup", search: "?lineup&kinds=WildSoybeanGatherer,SoybeanFarm,TofuPress", wanted: ["wild_soybean_gatherer", "soybean_farm", "tofu_press"] },
  "lineup:bakery": { name: "lineup", search: "?lineup&kinds=Bakery,Well&zoom=6", wanted: ["bakery", "well"] },
  "lineup:missing": { name: "lineup", search: "?lineup&kinds=Bakery,Well&zoom=6", wanted: ["bakery"], missing: ["well"] },
  "lineup:nature": { name: "lineup", search: "?lineup&nature&zoom=2.8", wanted: ["oak", "pine", "stones", "wheat"] },
  "lineup:screenshot": { name: "lineup", search: "?lineup&kinds=Well&screenshot=x", wanted: ["well"] },
  "capture:screenshot": { name: "capture", search: "?seed=7&screenshot=x" },
  "capture:benchmark": { name: "capture", search: "?seed=7&bench-frames=1" },
  "catalogue": { name: "catalogue", search: "?demo&seed=7&map-size=128" },
};
export const gameIds = Object.keys(games);

export function selectCases(ids, args = process.argv.slice(2)) {
  if (!args.length) return ids;
  if (args.length === 1 && args[0] === "--list") {
    console.log(ids.join("\n"));
    return [];
  }
  const [flag, pattern] = args;
  if (args.length !== 2 || flag !== "-k" || !pattern.trim() || pattern.startsWith("-")) {
    throw new Error("Expected --list or -k <case or substring>");
  }
  if (ids.includes(pattern)) return [pattern];
  const matches = ids.filter(id => id.includes(pattern));
  if (!matches.length) throw new Error(`No test matches ${pattern}. Use --list to see case names.`);
  return matches;
}

export async function runGameTests(selected) {
  const jobs = Object.entries(games).filter(([id]) => selected.includes(id));
  if (!jobs.length) return;
  const wasm = process.env.ROADFOLK_WASM || join(root, "target/release/nativeweb.wasm");
  if (!process.env.ROADFOLK_WASM) {
    execFileSync(join(root, "tools/build"), ["--wasm", "nativeweb", "nativeweb.wasm"],
      { cwd: root, stdio: ["ignore", "ignore", "inherit"] });
  }
  function run([id, job], module = wasm, figures) {
    return new Promise((resolve, reject) => {
      const worker = new Worker(new URL("./test_game.mjs", import.meta.url),
        { workerData: { ...job, wasm: module, figures } });
      worker.once("message", resolve);
      worker.once("error", reject);
      worker.once("exit", code => reject(new Error(`${id} ended with ${code}`)));
    });
  }

  // Only these cases synchronously bake the whole figure catalogue. Pin a
  // single Wasm image even if a watcher replaces the file during the run.
  const captures = jobs.filter(([id]) => ["capture:screenshot", "capture:benchmark", "walkCapture"].includes(id));
  // Sampling can consume a complete bank, but may finish too early to produce one.
  if (captures.length && selected.includes("sampling")) captures.push(jobs.find(([id]) => id === "sampling"));
  const module = captures.length > 1 && readFileSync(wasm);
  const first = module && run(captures[0], module, new Map());
  const results = await Promise.allSettled(jobs.map(async job => {
    if (!first || !captures.includes(job)) return (await run(job)).message;
    if (job === captures[0]) return (await first).message;
    // A failure in the cold case must still let the others run independently.
    const figures = await first.then(r => r.figures, () => undefined);
    return (await run(job, module, figures)).message;
  }));
  for (const [i, result] of results.entries()) {
    const [id] = jobs[i];
    if (result.status === "fulfilled") console.log(`PASS ${id} — ${result.value}`);
    else console.error(`FAIL ${id}`);
  }
  const failed = results.filter(r => r.status === "rejected").map(r => r.reason);
  if (failed.length) throw failed.length === 1 ? failed[0] : new AggregateError(failed, "game tests failed");
}
