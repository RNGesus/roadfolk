// Compare the release browser renderers in a private hardware session.
//
// First run tools/web-dev --once. Each navigation creates a
// fresh game. Timed suites include a discarded round. Load and pacing tests
// pair a cold run with a warm run on the same origin. The lock spans all
// navigations, including setup, validation and browser shutdown.
import { execFile, spawnSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import {
  closeSync, createReadStream, mkdirSync, mkdtempSync, openSync, readFileSync, realpathSync,
  readdirSync, rmSync, statSync, symlinkSync, writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, dirname, extname, join, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";

const HERE = dirname(realpathSync(fileURLToPath(import.meta.url)));
export const ROOT = resolve(HERE, "../..");
export const WEB = join(ROOT, "target/web");
export const FLAGS = "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,"
  + "--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native";
export const BACKENDS = ["webgl2", "webgpu"];
export const SUITES = ["all", "first", "catalogue", "play", "diagnostics", "captures", "staged",
  "motion", "smoke", "verify", "interrupt", "sampling"];
export const LOCK_PATH = "/tmp/roadfolk-browser-perf.lock";
const PIXEL_SUITES = new Set(["captures", "staged", "sampling", "motion"]);

const USAGE = `usage: run.mjs [-h] [--runs RUNS] [--quick] [--plan]
               [--scenes SCENES [SCENES ...]] [--save SAVE]
               [--expect-gl EXPECT_GL] [--expect-webgpu EXPECT_WEBGPU]
               [--seams] [--output OUTPUT]
               {${SUITES.join(",")}}`;

const HELP = `${USAGE}

Compare the release browser renderers in a private hardware session. First run
tools/web-dev --once. Each navigation creates a fresh game.
Timed suites include a discarded round. Load and pacing tests pair a cold run
with a warm run on the same origin. The lock spans all navigations, including
setup, validation and browser shutdown.

positional arguments:
  {${SUITES.join(",")}}

options:
  -h, --help            show this help message and exit
  --runs RUNS           timed rounds after round zero (default 4)
  --quick               use two measured rounds and map only for play and all
  --plan                print trial counts by mode without running
  --scenes SCENES [SCENES ...]
                        override play or capture scenes
  --save SAVE           use a saved world for map or walking captures
  --expect-gl EXPECT_GL
                        required hardware substring in the unmasked GL
                        renderer
  --expect-webgpu EXPECT_WEBGPU
                        required hardware substring in WebGPU adapter
                        information
  --seams               audit the raw parts and geometry in verify
  --output OUTPUT
`;

export class UsageError extends Error {
  constructor(message) {
    super(message);
    this.name = "UsageError";
  }
}

export function retryWait(message) {
  let response;
  try {
    response = JSON.parse(message);
  } catch {
    return message.includes("timed out: Runtime.evaluate");
  }
  if (response !== null && typeof response === "object" && !Array.isArray(response)
      && response.code === "page_wedged") {
    const data = response.data;
    return data !== null && typeof data === "object" && !Array.isArray(data) && data.replaced === false;
  }
  return message.includes("timed out: Runtime.evaluate");
}

export function trials(suite, runs, scenes) {
  const out = [];
  const yieldTrial = (run, trial) => out.push([run, trial]);
  const sceneList = scenes && scenes.length ? scenes : null;
  const backendPair = BACKENDS;

  if (suite === "sampling") {
    for (const scene of sceneList ?? ["map", "far", "close"]) {
      for (const schedule of ["split", "together", "wide"]) {
        yieldTrial(1, { mode: "sampling", scene, backend: "webgl2", schedule });
      }
    }
    return out;
  }
  if (suite === "verify") {
    yieldTrial(1, { mode: "catalogue", backend: "webgl2", verify: "record" });
    yieldTrial(1, { mode: "catalogue", backend: "webgpu", verify: "compare" });
    yieldTrial(1, { mode: "clear" });
    for (const [cache, action] of [["cold", "record"], ["warm", "identical"]]) {
      yieldTrial(1, { mode: "play", scene: "map", backend: "webgpu", cache, verify: action, gaps: 60 });
    }
    return out;
  }
  if (suite === "interrupt") {
    for (const mode of ["interrupt", "loss-picking", "recover", "loss-photo", "loss-bake", "loss-quota"]) {
      yieldTrial(1, { mode, backend: mode === "recover" ? "webgl2" : "webgpu" });
    }
    return out;
  }
  if (suite === "smoke") {
    for (const [mode, backend] of [["unsupported", "webgpu"], ["fallback", "auto"], ["loss", "webgpu"]]) {
      yieldTrial(1, { mode, backend });
    }
    yieldTrial(1, { mode: "clear" });
    for (const [backend, cache] of [["webgl2", "cold"], ["webgpu", "figures"], ["webgpu", "warm"], ["webgl2", "warm"]]) {
      const trial = { mode: "input", backend, cache, diagnose: 1 };
      if (cache !== "warm") trial.switch = 1;
      yieldTrial(1, trial);
    }
    return out;
  }
  if (suite === "motion") {
    for (const scene of sceneList ?? ["map", "traverse"]) {
      for (const backend of backendPair) {
        yieldTrial(1, { mode: "motion", scene, backend });
      }
    }
    return out;
  }
  if (suite === "captures") {
    for (const scene of sceneList ?? ["map", "far", "close", "ruin", "palette", "stock", "menu", "noon",
      "night", "lineup", "mill", "parts", "animals", "walk", "tower", "side", "forest"]) {
      for (const backend of backendPair) {
        yieldTrial(1, { mode: "capture", scene, backend });
      }
    }
    return out;
  }
  if (suite === "staged") {
    for (const scene of sceneList ?? ["map", "far", "walk", "forest"]) {
      for (const backend of backendPair) {
        yieldTrial(1, { mode: "clear" });
        for (const cache of ["cold", "warm"]) {
          yieldTrial(1, { mode: "staged", scene, backend, cache });
        }
      }
    }
    return out;
  }

  const diagnose = suite === "diagnostics";
  const extra = diagnose ? { diagnose: 1 } : {};
  const runList = diagnose ? [1] : Array.from({ length: runs + 1 }, (_, index) => index);
  for (const run of runList) {
    const order = run % 2 === 0 ? backendPair : backendPair.slice().reverse();
    if (suite === "first") {
      for (const backend of order) yieldTrial(run, { mode: "first", backend });
    }
    if (["catalogue", "diagnostics", "all"].includes(suite)) {
      for (const backend of order) yieldTrial(run, { mode: "catalogue", backend, ...extra });
    }
    if (["play", "diagnostics", "all"].includes(suite)) {
      const playScenes = sceneList ?? ["map", "walk", "forest"];
      for (const [i, scene] of playScenes.entries()) {
        for (const backend of (i % 2 === 0 ? order : order.slice().reverse())) {
          yieldTrial(run, { mode: "clear" });
          for (const cache of ["cold", "warm"]) {
            yieldTrial(run, { mode: "play", scene, backend, cache, ...extra });
          }
        }
      }
    }
  }
  return out;
}

export function modeCounts(suite, runs, scenes) {
  const counts = {};
  for (const [, trial] of trials(suite, runs, scenes)) {
    const mode = trial.mode;
    counts[mode] = (counts[mode] ?? 0) + 1;
  }
  return counts;
}

function compareCodePoints(a, b) {
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    const left = a.codePointAt(i);
    const right = b.codePointAt(j);
    if (left !== right) return left < right ? -1 : 1;
    i += left > 0xffff ? 2 : 1;
    j += right > 0xffff ? 2 : 1;
  }
  return (a.length - i) - (b.length - j);
}

function comparePathParts(a, b) {
  const length = Math.min(a.length, b.length);
  for (let i = 0; i < length; i++) {
    const order = compareCodePoints(a[i], b[i]);
    if (order) return order;
  }
  return a.length - b.length;
}

export function fingerprint(webDir = WEB) {
  const base = resolve(webDir);
  const manifest = JSON.parse(readFileSync(join(base, "build.json"), "utf8"));
  if (!manifest || !manifest.ok || manifest.building) {
    throw new Error("Build with tools/web-dev --once first");
  }
  const files = [];
  const visit = (directory) => {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const full = join(directory, entry.name);
      if (entry.isDirectory()) {
        visit(full);
        continue;
      }
      if (entry.isFile()) {
        files.push(full);
        continue;
      }
      if (entry.isSymbolicLink()) {
        try {
          if (statSync(full).isFile()) files.push(full);
        } catch {
          // Dangling links are not files.
        }
      }
    }
  };
  visit(base);
  const items = [];
  for (const full of files) {
    const rel = full.slice(base.length + 1).split(sep);
    if (["build.json", "native.wasm.gz"].includes(rel[rel.length - 1])) continue;
    items.push({ full, rel });
  }
  items.sort((a, b) => comparePathParts(a.rel, b.rel));
  const digest = createHash("sha256");
  for (const { full, rel } of items) {
    digest.update(rel.join("/"), "utf8");
    digest.update(Buffer.from([0]));
    digest.update(createHash("sha256").update(readFileSync(full)).digest());
  }
  const wasm = createHash("sha256").update(readFileSync(join(base, "native.wasm"))).digest("hex");
  return { build: manifest.id, inputs: digest.digest("hex"), wasm };
}

export function release(entry, name, { root = ROOT, run = spawnSync } = {}) {
  if (!name || name === "." || name === ".." || basename(name) !== name) {
    throw new Error(`Expected an executable name, got ${JSON.stringify(name)}`);
  }
  const result = run(join(root, "tools/build"), [entry, name], {
    cwd: root, encoding: "utf8", maxBuffer: 16 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error((result.stderr || "").trim() || `Could not build ${entry}`);
  }
  return (result.stdout || "").trim() || join(root, "target/release", name);
}

export function pixelTool(suite, { env = process.env, build = release } = {}) {
  if (PIXEL_SUITES.has(suite)) return env.PIXELS_BIN || build("pngdiff.pixels.main", "pixels");
  return null;
}

export function checkCapture(exe, mode, path) {
  const result = spawnSync(exe, ["--check", mode, "--", String(path)], {
    encoding: "utf8", maxBuffer: 16 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error((result.stderr || "").trim() || `Capture check failed: ${path}`);
  }
  return (result.stdout || "").trim();
}

export function acquireSessionLock(lockPath = LOCK_PATH) {
  const fd = openSync(lockPath, "a");
  try {
    const result = spawnSync("flock", ["-x", "3"], {
      stdio: ["ignore", "ignore", "pipe", fd], encoding: "utf8",
    });
    if (result.error) throw result.error;
    if (result.status !== 0) {
      throw new Error((result.stderr || "").trim() || `Could not lock ${lockPath}`);
    }
  } catch (error) {
    closeSync(fd);
    throw error;
  }
  let released = false;
  return () => {
    if (released) return;
    released = true;
    closeSync(fd);
  };
}

const MIME = {
  ".html": "text/html",
  ".htm": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".wasm": "application/wasm",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".webp": "image/webp",
  ".svg": "image/svg+xml",
  ".ico": "image/vnd.microsoft.icon",
  ".txt": "text/plain",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".ttf": "font/ttf",
  ".wav": "audio/wav",
  ".ogg": "audio/ogg",
  ".mp3": "audio/mpeg",
  ".webmanifest": "application/manifest+json",
};

function sendError(res, code, message) {
  const body = Buffer.from(`Error response\n${code} ${message}\n`);
  res.writeHead(code, {
    "Content-Type": "text/plain; charset=utf-8",
    "Content-Length": body.length,
  });
  res.end(body);
}

function sendFile(req, res, file, info) {
  res.writeHead(200, {
    "Content-Type": MIME[extname(file).toLowerCase()] ?? "application/octet-stream",
    "Content-Length": info.size,
  });
  if (req.method === "HEAD") {
    res.end();
    return;
  }
  const stream = createReadStream(file);
  stream.on("error", () => {
    if (!res.headersSent) sendError(res, 404, "File not found");
    else res.destroy();
  });
  res.on("close", () => {
    if (!stream.destroyed) stream.destroy();
  });
  stream.pipe(res);
}

function handleRequest(root, req, res) {
  const method = req.method ?? "GET";
  if (method !== "GET" && method !== "HEAD") {
    sendError(res, 501, "Unsupported method");
    return;
  }
  const rawUrl = String(req.url ?? "");
  const queryIndex = rawUrl.indexOf("?");
  const pathname = queryIndex === -1 ? rawUrl : rawUrl.slice(0, queryIndex);
  let decoded;
  try {
    decoded = decodeURIComponent(pathname);
  } catch {
    sendError(res, 400, "Bad request");
    return;
  }
  const segments = decoded.split("/").filter(part => part !== "" && part !== "." && part !== "..");
  const file = join(root, ...segments);
  let info;
  try {
    info = statSync(file);
  } catch {
    sendError(res, 404, "File not found");
    return;
  }
  if (info.isDirectory()) {
    if (!pathname.endsWith("/")) {
      const query = queryIndex === -1 ? "" : rawUrl.slice(queryIndex);
      res.writeHead(301, { "Location": `${pathname}/${query}`, "Content-Length": 0 });
      res.end();
      return;
    }
    for (const name of ["index.html", "index.htm"]) {
      const candidate = join(file, name);
      try {
        const candidateInfo = statSync(candidate);
        if (candidateInfo.isFile()) {
          sendFile(req, res, candidate, candidateInfo);
          return;
        }
      } catch {
        // Try the next index name.
      }
    }
    sendError(res, 404, "File not found");
    return;
  }
  if (!info.isFile()) {
    sendError(res, 404, "File not found");
    return;
  }
  sendFile(req, res, file, info);
}

export async function startStaticServer(directory) {
  const root = resolve(directory);
  const server = createServer((req, res) => {
    try {
      handleRequest(root, req, res);
    } catch {
      if (!res.headersSent) sendError(res, 500, "Internal Server Error");
      else res.destroy();
    }
  });
  server.on("clientError", (_error, socket) => socket.destroy());
  await new Promise((resolvePromise, reject) => {
    const onError = (error) => reject(error);
    server.once("error", onError);
    server.listen(0, "127.0.0.1", () => {
      server.removeListener("error", onError);
      resolvePromise();
    });
  });
  const address = server.address();
  let closed = false;
  return {
    server,
    port: address.port,
    origin: `http://127.0.0.1:${address.port}`,
    close() {
      if (closed) return Promise.resolve();
      closed = true;
      return new Promise(resolvePromise => {
        server.close(() => resolvePromise());
        if (typeof server.closeAllConnections === "function") server.closeAllConnections();
      });
    },
  };
}

export function makeBrowser(session) {
  return async function browser(...command) {
    const args = ["--session", session, "--json", ...command];
    const result = await new Promise(resolvePromise => {
      execFile("agent-browser", args, {
        encoding: "utf8", timeout: 250000, maxBuffer: 128 * 1024 * 1024,
      }, (error, stdout, stderr) => resolvePromise({ error, stdout, stderr }));
    });
    const { error, stdout, stderr } = result;
    if (error) {
      if (error.killed && error.signal) {
        throw new Error(`Command '${["agent-browser", ...args].join(" ")}' timed out after 250 seconds`);
      }
      if (typeof error.code === "number" || error.signal) {
        throw new Error((stdout || "").trim() || (stderr || "").trim());
      }
      throw error;
    }
    return JSON.parse(stdout).data;
  };
}

function rendererText(driver) {
  return JSON.stringify(driver) ?? "null";
}

export async function packaged(origin, browser, args, build, options = {}) {
  const currentBuild = options.fingerprint ?? fingerprint;
  const out = options.stdout ?? process.stdout;

  const verify = async (mode, backend) => {
    await browser("wait", "--fn", "!!window.checkPackaged", "--timeout", "30000");
    const result = (await browser("eval", `checkPackaged('${mode}', '${backend}')`)).result;
    if (!isDeepStrictEqual(build, currentBuild())) {
      throw new Error("The web build changed during the comparison");
    }
    const expect = backend === "webgpu" ? args.expectWebgpu : args.expectGl;
    if (mode !== "disabled" && expect
        && !rendererText(result.driver).toLowerCase().includes(expect.toLowerCase())) {
      throw new Error(`Unverified hardware: ${rendererText(result.driver)}`);
    }
    out.write(`${JSON.stringify({ ...build, suite: "packaged", ...result })}\n`);
  };

  for (const [mode, requested] of [
    ["default", ""], ["auto", "auto"], ["control", "webgl2"], ["missing", "webgpu"],
    ["loss", "webgpu"], ["quota", "webgpu"], ["trap", "webgpu"],
    ["disabled", "webgpu"], ["fallback", ""], ["fallback-auto", "auto"],
  ]) {
    const query = "?seed=7&warmup=120&agent" + (requested ? "&backend=" + requested : "");
    await browser("open", `${origin}/target/web/${query}#${mode}`);
    await verify(mode, mode === "control" || mode.startsWith("fallback") ? "webgl2" : "webgpu");
    if (["loss", "quota", "trap"].includes(mode)) {
      await browser("click", "#status a");
      await browser("wait", "--url", "**/target/web/?backend=webgl2*");
      await verify(mode + "-return", "webgl2");
    }
    await browser("open", "about:blank");
  }
}

function encodeQuery(trial) {
  const encode = (value) => encodeURIComponent(String(value))
    .replace(/%20/g, "+")
    .replace(/[!'()*]/g, character => "%" + character.charCodeAt(0).toString(16).toUpperCase());
  return Object.entries(trial).map(([key, value]) => `${encode(key)}=${encode(value)}`).join("&");
}

export function decodeBase64Strict(image) {
  if (typeof image !== "string" || !/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(image)) {
    throw new Error("Only base64 data is allowed");
  }
  return Buffer.from(image, "base64");
}

export async function bench(origin, args, pixels, options = {}) {
  const browserFactory = options.browserFactory ?? makeBrowser;
  const currentBuild = options.fingerprint ?? fingerprint;
  const check = options.checkCapture ?? checkCapture;
  const out = options.stdout ?? process.stdout;
  const err = options.stderr ?? process.stderr;
  const session = "roadfolk-gpu-" + randomBytes(6).toString("hex");
  const identity = new Map();
  const views = new Map();
  let build = currentBuild();
  const browser = browserFactory(session);

  try {
    const init = args.suite === "interrupt" ? ["--init-script", join(HERE, "packaged.js")] : [];
    await browser("--args", FLAGS, ...init, "--idle-timeout", "6m", "open", "about:blank");
    await browser("set", "viewport", "1280", "720");
    if (args.suite === "interrupt") {
      await packaged(origin, browser, args, build, {
        fingerprint: currentBuild, stdout: out,
      });
    }
    if (args.save !== null && args.save !== undefined) {
      // This is the disposable runner origin. A capture has read-only
      // access to the slot through the normal page interface.
      await browser("open", origin + "/web/build.json");
      const data = readFileSync(args.save).toString("base64");
      await browser("eval", "window.slot = ''");
      for (let offset = 0; offset < data.length; offset += 65536) {
        await browser("eval", `void (window.slot += '${data.slice(offset, offset + 65536)}')`);
      }
      await browser("eval", "localStorage.setItem('roadfolk/autosave.sav', window.slot)");
    }
    for (const [run, trial] of trials(args.suite, args.runs, args.scenes)) {
      if (args.save !== null && args.save !== undefined) trial.saved = 1;
      if (args.seams && trial.mode === "catalogue") trial.seams = 1;
      const query = encodeQuery(trial);
      err.write(`${session}  ${run}  ${query}\n`);
      await browser("open", `${origin}/renderer-check/?${query}`);
      // A fixed-time capture synchronously prepares the entire world.
      // Chromium can time out a CDP evaluation during that single Wasm
      // call. Retry only the wait on the same page, never a slow trial.
      for (let attempt = 0; attempt < 2; attempt++) {
        try {
          await browser("wait", "--fn", '!!document.querySelector("#result")?.dataset.status',
            "--timeout", "220000");
          break;
        } catch (error) {
          if (attempt || !retryWait(String(error.message))) throw error;
        }
      }
      const result = (await browser("eval",
        'JSON.parse(document.querySelector("#result").textContent)')).result;
      if (result.error) throw new Error(JSON.stringify(result));
      if (trial.mode === "clear") continue;
      if (!isDeepStrictEqual(build, currentBuild())) {
        throw new Error("The web build changed during the comparison");
      }
      const backend = trial.backend;
      if (result.backend !== backend || result.mode !== trial.mode) {
        throw new Error("Unexpected trial");
      }
      if (BACKENDS.includes(backend) && Object.hasOwn(result, "driver")) {
        if (!identity.has(backend)) identity.set(backend, result.driver);
        if (!isDeepStrictEqual(identity.get(backend), result.driver)) {
          throw new Error("Renderer identity changed within the series");
        }
        const expect = backend === "webgpu" ? args.expectWebgpu : args.expectGl;
        if (expect && !rendererText(result.driver).toLowerCase().includes(expect.toLowerCase())) {
          throw new Error(`Unverified hardware: ${rendererText(result.driver)}`);
        }
      }
      let name = trial.scene;
      if (["capture", "staged", "sampling"].includes(trial.mode)) {
        if (trial.mode === "sampling") name += "-" + trial.schedule;
        if (trial.mode === "staged") {
          const view = result.view;
          if (!view.camera || !Object.keys(view.camera).length) {
            throw new Error(`Unmatched staged camera, tick or elapsed time for ${name}`);
          }
          if (!views.has(name)) views.set(name, view);
          if (!isDeepStrictEqual(view, views.get(name))) {
            throw new Error(`Unmatched staged camera, tick or elapsed time for ${name}`);
          }
          name += "-" + trial.cache;
        }
        const path = join(args.output, `${name}-${backend}.png`);
        await browser("screenshot", resolve(path));
        if (trial.mode === "sampling") {
          result.frameHash = check(pixels, "sampling", path);
        } else {
          check(pixels, "still", path);
        }
      }
      if (trial.mode === "motion") {
        const folder = join(args.output, trial.scene, backend);
        if (result.film !== 60) {
          throw new Error(`Expected 60 motion frames in ${folder}`);
        }
        mkdirSync(folder, { recursive: true });
        for (let i = 0; i < result.film; i++) {
          const image = (await browser("eval", `window.film[${i}]`)).result;
          writeFileSync(join(folder, `${String(i).padStart(2, "0")}.png`), decodeBase64Strict(image));
        }
        check(pixels, "motion", folder);
      }
      out.write(`${JSON.stringify({ ...build, run, ...result })}\n`);
      if (trial.mode === "sampling") {
        const current = {};
        for (const key of ["view", "atlas", "frameHash"]) current[key] = result[key];
        if (!views.has(trial.scene)) views.set(trial.scene, current);
        const before = views.get(trial.scene);
        const changed = Object.keys(current).filter(key => !isDeepStrictEqual(before[key], current[key]));
        if (changed.length) {
          throw new Error(`${name} changed ${changed.join(", ")}`);
        }
      }
      await browser("open", "about:blank");
    }
  } finally {
    await browser("close");
  }
}

const LONG_OPTIONS = {
  "--help": { key: "help", value: false },
  "--runs": { key: "runs", value: "int" },
  "--quick": { key: "quick", value: false },
  "--plan": { key: "plan", value: false },
  "--scenes": { key: "scenes", value: "scenes" },
  "--save": { key: "save", value: "string" },
  "--expect-gl": { key: "expectGl", value: "string" },
  "--expect-webgpu": { key: "expectWebgpu", value: "string" },
  "--seams": { key: "seams", value: false },
  "--output": { key: "output", value: "string" },
};
const NEGATIVE_NUMBER = /^-\d+$|^-\d*\.\d+$/;

function looksLikeOption(token) {
  return token.startsWith("-") && token !== "-" && !NEGATIVE_NUMBER.test(token);
}

export function parseCli(argv) {
  const values = {
    suite: null,
    runs: null,
    quick: false,
    plan: false,
    scenes: null,
    save: null,
    expectGl: null,
    expectWebgpu: null,
    seams: false,
    output: join(ROOT, "target/webgpu"),
  };
  const positionals = [];
  let endOptions = false;
  for (let i = 0; i < argv.length; i++) {
    const token = argv[i];
    if (!endOptions && token === "--") {
      endOptions = true;
      continue;
    }
    if (!endOptions && token.startsWith("--") && token.length > 2) {
      const equals = token.indexOf("=");
      const rawName = equals === -1 ? token : token.slice(0, equals);
      const inline = equals === -1 ? null : token.slice(equals + 1);
      const matches = Object.keys(LONG_OPTIONS).filter(name => name === rawName || name.startsWith(rawName));
      if (!matches.length) throw new UsageError(`unrecognized arguments: ${token}`);
      if (matches.length > 1 && !matches.includes(rawName)) {
        throw new UsageError(`ambiguous option: ${rawName} could match ${matches.join(", ")}`);
      }
      const name = matches.includes(rawName) ? rawName : matches[0];
      const option = LONG_OPTIONS[name];
      if (name === "--help") {
        if (inline !== null) {
          throw new UsageError(`argument -h/--help: ignored explicit argument '${inline}'`);
        }
        return { help: true };
      }
      if (!option.value) {
        if (inline !== null) {
          throw new UsageError(`argument ${name}: ignored explicit argument '${inline}'`);
        }
        values[option.key] = true;
        continue;
      }
      if (option.value === "scenes") {
        if (inline !== null) {
          values.scenes = [inline];
          continue;
        }
        const collected = [];
        while (i + 1 < argv.length && !looksLikeOption(argv[i + 1])) {
          collected.push(argv[++i]);
        }
        if (!collected.length) {
          throw new UsageError("argument --scenes: expected at least one argument");
        }
        values.scenes = collected;
        continue;
      }
      let value;
      if (inline !== null) {
        value = inline;
      } else {
        if (i + 1 >= argv.length || looksLikeOption(argv[i + 1])) {
          throw new UsageError(`argument ${name}: expected one argument`);
        }
        value = argv[++i];
      }
      if (option.value === "int") {
        const text = value.trim();
        if (!/^[+-]?\d(?:_?\d)*$/.test(text)) {
          throw new UsageError(`argument ${name}: invalid int value: '${value}'`);
        }
        values[option.key] = Number(text.replaceAll("_", ""));
      } else {
        values[option.key] = value;
      }
      continue;
    }
    if (!endOptions && token.startsWith("-") && token !== "-") {
      if (token === "-h") return { help: true };
      throw new UsageError(`unrecognized arguments: ${token}`);
    }
    positionals.push(token);
  }
  if (!positionals.length) {
    throw new UsageError("the following arguments are required: suite");
  }
  if (positionals.length > 1) {
    throw new UsageError(`unrecognized arguments: ${positionals.slice(1).join(" ")}`);
  }
  const suite = positionals[0];
  if (!SUITES.includes(suite)) {
    throw new UsageError(`argument suite: invalid choice: '${suite}' (choose from ${SUITES.join(", ")})`);
  }
  values.suite = suite;
  const args = values;
  if (args.scenes?.some(name => !/^[\w-]+$/.test(name))) throw new UsageError("Invalid scene name");
  if (args.seams && args.suite !== "verify") {
    throw new UsageError("--seams requires verify");
  }
  if (args.quick) {
    if (!["all", "play", "catalogue", "first"].includes(args.suite)) {
      throw new UsageError("--quick is only valid for all, play, catalogue or first");
    }
    if (args.runs !== null) {
      throw new UsageError("--quick cannot be combined with --runs");
    }
  }
  if (args.runs === null) {
    args.runs = args.quick ? 2 : 4;
  }
  if (args.runs < 1) {
    throw new UsageError("--runs must be positive");
  }
  if (args.save !== null) {
    if (!["captures", "motion"].includes(args.suite)) {
      throw new UsageError("--save is only valid for captures or motion");
    }
    args.scenes = args.scenes && args.scenes.length ? args.scenes : ["map", "walk"];
  }
  if (args.quick && ["all", "play"].includes(args.suite) && args.scenes === null) {
    args.scenes = ["map"];
  }
  return args;
}

export async function main(argv = process.argv.slice(2), options = {}) {
  const {
    stdout = process.stdout,
    stderr = process.stderr,
    lockPath = LOCK_PATH,
    acquireLock = acquireSessionLock,
    pixelTool: resolvePixels = pixelTool,
    bench: runBench = bench,
    startServer = startStaticServer,
  } = options;
  let args;
  try {
    args = parseCli(argv);
  } catch (error) {
    if (error instanceof UsageError) {
      stderr.write(`${USAGE}\nrun.mjs: error: ${error.message}\n`);
      return 2;
    }
    throw error;
  }
  if (args.help) {
    stdout.write(HELP);
    return 0;
  }
  if (args.plan) {
    const counts = modeCounts(args.suite, args.runs, args.scenes);
    for (const mode of Object.keys(counts).sort()) {
      stdout.write(`${mode}: ${counts[mode]}\n`);
    }
    return 0;
  }
  mkdirSync(args.output, { recursive: true });
  // Serve only the packaged game and the harness, under a disposable loopback origin.
  const unlock = acquireLock(lockPath);
  try {
    const pixels = resolvePixels(args.suite);
    const temporary = mkdtempSync(join(tmpdir(), "roadfolk-webgpu-"));
    try {
      mkdirSync(join(temporary, "target"));
      for (const [path, destination] of [
        ["web", WEB], ["assets", join(WEB, "assets")], ["target/web", WEB], ["renderer-check", HERE],
      ]) {
        symlinkSync(destination, join(temporary, path), "dir");
      }
      const server = await startServer(temporary);
      try {
        await runBench(server.origin, args, pixels);
      } finally {
        await server.close();
      }
    } finally {
      rmSync(temporary, { recursive: true, force: true });
    }
  } finally {
    unlock();
  }
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    process.exitCode = await main();
  } catch (error) {
    process.exitCode = 1;
    const message = error instanceof Error ? error.message : String(error);
    process.stderr.write(`Browser comparison failed: ${message}\n`);
  }
}
