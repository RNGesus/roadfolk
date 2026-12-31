// Browser timing uses the live server's HTTP semantics but exposes no tuning.
import { randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual, parseArgs } from "node:util";
import { createDevServer } from "./web-server.mjs";
import { ROOT, LOCK_PATH, FLAGS, acquireSessionLock, makeBrowser } from "./webgpu/run.mjs";

export const SCENES = [
  ["map", "demo&seed=7&warmup=12000&zoom=2.8&agent"],
  ["walk", "walk&demo&seed=7&warmup=12000&agent"],
];

export function median(values) {
  if (!values.length) throw new Error("median requires at least one value");
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

export function summarize(rows) {
  return {
    wasm: median(rows.map(row => row.wasmMs)),
    first: median(rows.map(row => row.firstFrameMs)),
    early: median(rows.map(row => row.early.fps)),
    later: median(rows.map(row => row.later.fps)),
  };
}

function formatFixed(value, digits) {
  return value.toLocaleString("en-US", {useGrouping: false, minimumFractionDigits: digits,
    maximumFractionDigits: digits, roundingMode: "halfEven"});
}

export function formatSummary(mode, stats) {
  return `${mode} medians  WASM ${formatFixed(stats.wasm, 1)} ms  first frame ${formatFixed(stats.first, 0)} ms  `
    + `early ${formatFixed(stats.early, 1)} fps  later ${formatFixed(stats.later, 1)} fps\n`;
}

export async function benchmark(origin, runs, buildPath, build, options = {}) {
  const { stdout = process.stdout, stderr = process.stderr, browserFactory = makeBrowser } = options;
  const session = `roadfolk-bench-${randomBytes(6).toString("hex")}`;
  const browser = browserFactory(session);
  const script = join(ROOT, "tools/bench-web.mjs");
  let renderer;
  const samples = new Map(SCENES.map(([mode]) => [mode, []]));
  try {
    await browser("--args", FLAGS, "--init-script", script, "--idle-timeout", "3m", "open", "about:blank");
    await browser("set", "viewport", "1280", "720");
    for (let i = 0; i < runs; i++) {
      const order = i % 2 === 0 ? SCENES : [...SCENES].reverse();
      for (const [mode, query] of order) {
        stderr.write(`${session}  run ${i + 1}/${runs}  ${mode}\n`);
        await browser("open", `${origin}/?${query}`);
        await browser("wait", "--fn", "!!window.roadfolkBenchmark || !!document.querySelector('#status a')", "--timeout", "120000");
        const reply = await browser("eval", "window.roadfolkBenchmark ?? { error: document.querySelector('#status').textContent }");
        const result = reply?.result;
        if (!isDeepStrictEqual(JSON.parse(readFileSync(buildPath, "utf8")), build)) {
          throw new Error("Web build changed during the benchmark");
        }
        if (result === null || typeof result !== "object" || Array.isArray(result)) {
          throw new Error("No benchmark result from the game page");
        }
        if (Object.hasOwn(result, "error")) throw new Error(String(result.error));
        if (result.mode !== mode || result.seed !== "7" || result.width !== 1280 || result.height !== 720) {
          throw new Error(`Unexpected game scene: ${JSON.stringify(result)}`);
        }
        renderer ??= result.renderer;
        if (!renderer || result.renderer !== renderer) throw new Error("Unidentified or changed WebGPU adapter");
        samples.get(mode).push(result);
        stdout.write(`${JSON.stringify({ run: i + 1, build: build.id, ...result })}\n`);
        await browser("open", "about:blank");
      }
    }
  } finally {
    await browser("close");
  }
  for (const [mode] of SCENES) {
    stderr.write(formatSummary(mode, summarize(samples.get(mode))));
  }
  return Object.fromEntries(samples);
}

export async function main(argv, {root = ROOT, lockPath = LOCK_PATH, run = benchmark} = {}) {
  const {values} = parseArgs({args:argv, options:{runs:{type:"string", default:"3"}, help:{type:"boolean", short:"h"}}});
  if (values.help) return console.log("Usage: node tools/bench.mjs [--runs N] (default 3 per scene)");
  const runs = Number(values.runs);
  if (!Number.isSafeInteger(runs) || runs < 1) throw Error("--runs must be positive");
  const release = acquireSessionLock(lockPath);
  try {
    const path = join(root, "target/web/build.json");
    const build = JSON.parse(readFileSync(path, "utf8"));
    if (!build.ok || !build.id || build.building) throw Error("Run tools/web-dev --once before timing");
    const server = createDevServer({root, readOnly:true});
    await new Promise((ok, fail) => server.once("error", fail).listen(0, "127.0.0.1", ok));
    try {
      await run(`http://127.0.0.1:${server.address().port}`, runs, path, build);
    } finally {
      await new Promise(done => server.close(done));
    }
  } finally { release(); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv.slice(2)).catch(err => {
    console.error(err.message);
    process.exitCode = err.code?.startsWith("ERR_PARSE_ARGS") || err.message.includes("--runs") ? 2 : 1;
  });
}
