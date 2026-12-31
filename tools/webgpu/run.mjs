// Check the release WebGPU game in a private hardware session.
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
export const SUITES = ["all", "first", "catalogue", "play", "diagnostics", "captures", "staged",
  "motion", "smoke", "verify", "interrupt", "sampling"];
export const LOCK_PATH = "/tmp/roadfolk-browser-perf.lock";
const PIXEL_SUITES = new Set(["captures", "staged", "sampling", "motion"]);

const USAGE = `usage: run.mjs [-h] [--runs RUNS] [--quick] [--plan]
               [--scenes SCENES [SCENES ...]] [--save SAVE]
               [--expect-webgpu EXPECT_WEBGPU]
               [--seams] [--output OUTPUT]
               {${SUITES.join(",")}}`;

const HELP = `${USAGE}

Check the release WebGPU game in a private hardware session. First run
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
  --expect-webgpu EXPECT_WEBGPU
                        required hardware substring in WebGPU adapter
                        information
  --seams               compare WebGPU part IDs under exact depth ties in verify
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

export function trials(suite, runs, scenes, seams = false) {
  const out = [];
  const page = (mode, options = {}, run = 1) => out.push([run, { mode, ...options }]);
  const sceneList = scenes?.length ? scenes : null;
  if (suite === "sampling") {
    for (const scene of sceneList ?? ["map", "far", "close"]) {
      for (const schedule of ["split", "together", "wide"]) page("sampling", { scene, schedule });
    }
  } else if (suite === "verify") {
    if (seams) page("catalogue", { verify: "record", seams: 1 });
    page("catalogue", seams ? { verify: "compare", seams: 1 } : { verify: "catalogue" });
    page("clear");
    page("play", { scene: "map", cache: "cold", verify: "record", gaps: 60 });
    page("play", { scene: "map", cache: "warm", verify: "identical", gaps: 60 });
  } else if (suite === "interrupt") {
    for (const mode of ["interrupt", "loss-picking", "recover", "loss-photo", "loss-bake", "loss-quota"]) page(mode);
  } else if (suite === "smoke") {
    page("unsupported");
    page("loss");
    page("clear");
    page("input", { cache: "cold", diagnose: 1, switch: 1 });
    page("input", { cache: "warm", diagnose: 1 });
  } else if (suite === "motion") {
    for (const scene of sceneList ?? ["map", "traverse"]) page("motion", { scene });
  } else if (suite === "captures") {
    for (const scene of sceneList ?? ["map", "far", "close", "ruin", "palette", "stock", "menu", "noon",
      "night", "lineup", "mill", "parts", "animals", "walk", "tower", "side", "forest"]) {
      page("capture", { scene });
    }
  } else if (suite === "staged") {
    for (const scene of sceneList ?? ["map", "far", "walk", "forest"]) {
      page("clear");
      for (const cache of ["cold", "warm"]) page("staged", { scene, cache });
    }
  } else {
    const diagnose = suite === "diagnostics";
    const extra = diagnose ? { diagnose: 1 } : {};
    const playScenes = sceneList ?? ["map", "walk", "forest"];
    for (let run = diagnose ? 1 : 0; run <= (diagnose ? 1 : runs); run++) {
      if (suite === "first") page("first", {}, run);
      if (["catalogue", "diagnostics", "all"].includes(suite)) page("catalogue", extra, run);
      if (["play", "diagnostics", "all"].includes(suite)) {
        for (const scene of playScenes) {
          page("clear", {}, run);
          for (const cache of ["cold", "warm"]) page("play", { scene, cache, ...extra }, run);
        }
      }
    }
  }
  return out;
}

export function modeCounts(suite, runs, scenes, seams) {
  const counts = {};
  for (const [, trial] of trials(suite, runs, scenes, seams)) {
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
  const verify = async mode => {
    await browser("wait", "--fn", "!!window.checkPackaged", "--timeout", "30000");
    const result = (await browser("eval", `checkPackaged('${mode}')`)).result;
    if (!isDeepStrictEqual(build, currentBuild())) throw new Error("The web build changed during the checks");
    if (result.devices && args.expectWebgpu &&
        !rendererText(result.driver).toLowerCase().includes(args.expectWebgpu.toLowerCase()))
      throw new Error(`Unverified hardware: ${rendererText(result.driver)}`);
    out.write(`${JSON.stringify({ ...build, suite: "packaged", ...result })}\n`);
  };

  const site = origin + "/target/web/";
  const fixture = readFileSync(join(ROOT, "fixtures/saves/dig-economy-0c73355.sav"));
  await browser("open", site + "build.json");
  await browser("eval", `localStorage.setItem("roadfolk/slot1.sav", "${fixture.toString("base64")}")`);
  const seed = "?seed=7&warmup=120&agent";
  for (const [mode, query] of [
    ["disabled", seed], ["disabled-legacy", seed + "&backend=webgl2"], ["insecure", seed],
    ["upgrade", "?agent"], ["old-save", "?backend=webgl2&continue&agent"], ["menu", "?agent"],
    ["default", seed], ["auto", seed + "&backend=auto"], ["legacy", seed + "&backend=webgl2"],
    ["missing", seed + "&backend=webgpu"], ["loss", seed], ["quota", seed], ["trap", seed],
  ]) {
    await browser("open", site + query + "#" + mode);
    await verify(mode);
    if (mode === "disabled") {
      await browser("click", "#saves");
      await browser("wait", "--url", "**/target/web/saves.html");
      await verify("export");
      const dir = mkdtempSync(join(tmpdir(), "roadfolk-download-"));
      try {
        const path = join(dir, "slot1.sav");
        await browser("download", 'a[download="slot1.sav"]', path);
        if (!readFileSync(path).equals(fixture)) throw new Error("Save download changed the original bytes");
        // A second loopback port gives the restored game a fresh store.
        const other = await startStaticServer(WEB);
        try {
          await browser("open", other.origin + "/saves.html");
          await browser("upload", "#restore input", path);
          await browser("click", "#restore button");
          await browser("wait", "--fn", "document.querySelector('#result').textContent !== 'Checking the save…'");
          const message = (await browser("eval", "document.querySelector('#result').textContent")).result;
          if (!message.startsWith("Restored to Slot 1.")) throw Error(message);
          const listed = (await browser("eval", `!!document.querySelector('a[download="slot1.sav"]') &&
            !document.querySelector('#message').textContent &&
            !document.querySelector('#restore input').files.length && !document.querySelector('#restore button').disabled &&
            !performance.getEntriesByType("resource").some(r => /\\/gpu\\//.test(r.name))`)).result;
          if (!listed) throw Error("Restore did not list the new slot independently of the renderer");
          // Opt the disposable page into observation, follow the real link
          // and confirm the only occupied slot with the normal menu key.
          const route = (await browser("eval", `document.querySelector('#load').search`)).result;
          if (route !== "?menu=load") throw Error("Restore did not offer Load game");
          await browser("eval", "document.querySelector('#load').search += '&agent'");
          await browser("click", "#load");
          await browser("wait", "--fn", "window.roadfolk?.state()?.panel === 'load'");
          await browser("press", "Enter");
          await browser("wait", "--fn", "window.roadfolk?.state()?.mode === 'map'");
          const restored = (await browser("eval", "window.roadfolk.state()")).result;
          if (restored.mode !== "map" || restored.seed !== "5" || restored.tick < 7100) throw Error("Wrong restored game");
          out.write(`${JSON.stringify({ ...build, suite: "packaged", mode: "restore", tick: restored.tick })}\n`);
        } finally { await other.close(); }
      } finally { rmSync(dir, { recursive: true, force: true }); }
    } else if (["loss", "quota", "trap", "missing"].includes(mode)) {
      // A live interruption already replaced the address with a safe menu.
      // Wait for a new document even when the link points to the same URL.
      await browser("eval", "window.leavingFailure = true");
      await browser("click", "#status a");
      await browser("wait", "--fn", "!window.leavingFailure && !!window.checkPackaged");
      await verify(mode + "-return");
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
  let identity;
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
    for (const [run, trial] of trials(args.suite, args.runs, args.scenes, args.seams)) {
      if (args.save !== null && args.save !== undefined) trial.saved = 1;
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
      if (result.backend !== "webgpu" || result.mode !== trial.mode) throw new Error("Unexpected trial");
      if (trial.mode !== "unsupported") {
        identity ??= result.driver;
        if (!identity || !isDeepStrictEqual(identity, result.driver))
          throw new Error("Missing or changed WebGPU adapter within the series");
        if (args.expectWebgpu && !rendererText(result.driver).toLowerCase().includes(args.expectWebgpu.toLowerCase()))
          throw new Error("Unverified hardware: " + rendererText(result.driver));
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
        const path = join(args.output, `${name}-webgpu.png`);
        await browser("screenshot", resolve(path));
        if (trial.mode === "sampling") {
          result.frameHash = check(pixels, "sampling", path);
        } else {
          check(pixels, "still", path);
        }
      }
      if (trial.mode === "motion") {
        const folder = join(args.output, trial.scene, "webgpu");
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
    const counts = modeCounts(args.suite, args.runs, args.scenes, args.seams);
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
        ["web", WEB], ["target/web", WEB], ["renderer-check", HERE],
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
