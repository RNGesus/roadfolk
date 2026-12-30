// HTTP and tuning server for tools/web-dev. Built-in Node modules only.
import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import fsp from "node:fs/promises";
import http from "node:http";
import path from "node:path";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";

const DEFAULT_ROOT = path.resolve(fileURLToPath(new URL("..", import.meta.url)));
const MAX_BODY = 65536;
const KNOB_RE = /^(\s*)([\w.-]+)(\s*=\s*)([^#\s]+)([ \t]*)(.*)$/;
const NAME_RE = /^[a-z0-9][a-z0-9-]{0,40}$/;
const FLOAT_RE = /^[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?|inf(?:inity)?|nan)$/i;
const MIME = {
  ".html": "text/html",
  ".htm": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".wasm": "application/wasm",
  ".txt": "text/plain",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".mp4": "video/mp4",
  ".webm": "video/webm",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".ttf": "font/ttf",
};

function defineOwn(object, key, value) {
  Object.defineProperty(object, key, { value, writable: true, enumerable: true, configurable: true });
}

function parseFloatStrict(text) {
  if (!FLOAT_RE.test(text)) throw new SyntaxError("invalid number");
  if (/^[+-]?nan$/i.test(text)) return NaN;
  if (/^[+-]?inf(?:inity)?$/i.test(text)) return text.startsWith("-") ? -Infinity : Infinity;
  return Number(text);
}

export function knobs(text) {
  const found = {};
  for (const line of String(text).split(/\r\n|\n|\r/)) {
    const match = KNOB_RE.exec(line);
    if (!match) continue;
    try {
      defineOwn(found, match[2], parseFloatStrict(match[4]));
    } catch {
      // Non-numeric values are comments as far as the tuner is concerned.
    }
  }
  return found;
}

export function number(value) {
  if (Number.isInteger(value)) return String(Math.trunc(value));
  return value.toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
}

export function acceptsGzip(header) {
  for (const item of String(header).toLowerCase().split(",")) {
    const semicolon = item.indexOf(";");
    const coding = semicolon < 0 ? item : item.slice(0, semicolon);
    if (coding.trim() !== "gzip") continue;
    if (semicolon < 0) return true;
    const match = /^q\s*=\s*(\d+(?:\.\d*)?)$/.exec(item.slice(semicolon + 1).trim());
    if (match) {
      const quality = Number(match[1]);
      if (quality > 0 && quality <= 1) return true;
    }
  }
  return false;
}

function within(base, target) {
  return target === base || target.startsWith(base.endsWith(path.sep) ? base : base + path.sep);
}

function relativeToRoot(paths, target) {
  const relative = path.relative(paths.rootAbs, target);
  if (!relative || relative === ".." || relative.startsWith(".." + path.sep) || path.isAbsolute(relative)) {
    throw new Error("path outside root");
  }
  return relative;
}

function readFileInside(paths, target) {
  relativeToRoot(paths, target);
  const real = fs.realpathSync(target);
  if (!within(paths.rootReal, real)) throw new Error("path outside root");
  const stat = fs.statSync(real);
  if (!stat.isFile()) throw new Error("not a file");
  return fs.readFileSync(real, "utf8");
}

function dirInside(paths, target) {
  relativeToRoot(paths, target);
  const real = fs.realpathSync(target);
  if (!within(paths.rootReal, real)) throw new Error("path outside root");
  if (!fs.statSync(real).isDirectory()) throw new Error("not a directory");
  return real;
}

// Walk and create directory components without following symlinks. Returns the
// safe real directory and basename for a target inside the checkout root.
function prepareParent(paths, target) {
  const relative = relativeToRoot(paths, target);
  const base = path.basename(relative);
  const relativeDir = path.dirname(relative);
  if (!base || base === "." || base === "..") throw new Error("bad target name");
  let dir = paths.rootReal;
  if (relativeDir && relativeDir !== ".") {
    for (const part of relativeDir.split(path.sep)) {
      if (!part || part === "." || part === "..") throw new Error("bad directory");
      dir = path.join(dir, part);
      let stat;
      try {
        stat = fs.lstatSync(dir);
      } catch (error) {
        if (error.code !== "ENOENT") throw error;
        fs.mkdirSync(dir);
        stat = fs.lstatSync(dir);
      }
      if (stat.isSymbolicLink()) throw new Error("refusing symlink directory");
      if (!stat.isDirectory()) throw new Error("not a directory");
    }
  }
  return { dir, target: path.join(dir, base) };
}

// Atomic rewrite through a fresh exclusive temp file. rename() replaces a
// symlink at the destination itself instead of following it.
function writeFileAtomicInside(paths, target, data) {
  const { dir, target: destination } = prepareParent(paths, target);
  const temp = path.join(dir, `.${path.basename(destination)}.${process.pid}.${crypto.randomBytes(8).toString("hex")}.tmp`);
  const flags = fs.constants.O_WRONLY | fs.constants.O_CREAT | fs.constants.O_EXCL | (fs.constants.O_NOFOLLOW ?? 0);
  let fd;
  try {
    fd = fs.openSync(temp, flags, 0o666);
    fs.writeFileSync(fd, data, "utf8");
    fs.closeSync(fd);
    fd = undefined;
    fs.renameSync(temp, destination);
  } catch (error) {
    if (fd !== undefined) {
      try { fs.closeSync(fd); } catch {}
    }
    try { fs.unlinkSync(temp); } catch {}
    throw error;
  }
}

function appendFileInside(paths, target, data) {
  const { target: destination } = prepareParent(paths, target);
  const flags = fs.constants.O_WRONLY | fs.constants.O_CREAT | fs.constants.O_APPEND | (fs.constants.O_NOFOLLOW ?? 0);
  const fd = fs.openSync(destination, flags, 0o666);
  try {
    fs.writeFileSync(fd, data, "utf8");
  } finally {
    fs.closeSync(fd);
  }
}

function splitLinesKeepEnds(text) {
  const lines = [];
  let start = 0;
  for (let index = 0; index < text.length; index++) {
    if (text[index] === "\n") {
      lines.push(text.slice(start, index + 1));
      start = index + 1;
    }
  }
  if (start < text.length) lines.push(text.slice(start));
  return lines;
}

function roundHalfEven(value) {
  const lower = Math.floor(value);
  const difference = value - lower;
  if (difference < 0.5) return lower;
  if (difference > 0.5) return lower + 1;
  return lower % 2 === 0 ? lower : lower + 1;
}

function setKnobsInFile(paths, changes) {
  const text = readFileInside(paths, paths.tuneFile);
  const lines = splitLinesKeepEnds(text);
  const matches = lines.map((line) => KNOB_RE.exec(line.endsWith("\n") ? line.slice(0, -1) : line));
  const columns = [];
  for (const match of matches) {
    if (match && match[6]) columns.push((match[1] + match[2] + match[3] + match[4] + match[5]).length);
  }
  let usual = 0;
  if (columns.length) {
    const counts = new Map();
    let best = 0;
    for (const column of columns) {
      const count = (counts.get(column) || 0) + 1;
      counts.set(column, count);
      if (count > best) {
        best = count;
        usual = column;
      }
    }
  }
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    const match = matches[index];
    if (!match || !Object.hasOwn(changes, match[2])) continue;
    const lead = match[1];
    const key = match[2];
    const equals = match[3];
    const rest = match[6];
    let value = changes[key];
    if (/^#\s*\S+\s+int\b/.test(rest)) value = roundHalfEven(value);
    const head = lead + key + equals + number(value);
    const tail = rest ? " ".repeat(Math.max(1, usual - head.length)) + rest : "";
    lines[index] = head + tail + (line.endsWith("\n") ? "\n" : "");
  }
  writeFileAtomicInside(paths, paths.tuneFile, lines.join(""));
}

function headerValues(req, name) {
  const values = [];
  const wanted = name.toLowerCase();
  for (let index = 0; index < req.rawHeaders.length; index += 2) {
    if (req.rawHeaders[index].toLowerCase() === wanted) values.push(req.rawHeaders[index + 1]);
  }
  return values;
}

function safeEqual(left, right) {
  const a = Buffer.from(left, "ascii");
  const b = Buffer.from(right, "ascii");
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

function canWriteTune(req, ctx) {
  // Do not trust proxy headers, or expose the key in any GET response.
  const hosts = headerValues(req, "host");
  const origins = headerValues(req, "origin");
  const keys = headerValues(req, "x-roadfolk-tune-key");
  if (hosts.length !== 1 || origins.length !== 1 || keys.length !== 1) return false;
  const direct = `http://${hosts[0].toLowerCase().replace(/:80$/, "")}`;
  const originAllowed = origins[0] === direct || origins[0] === ctx.server.tuneOrigin;
  if (!originAllowed) return false;
  if (!/^[\x00-\x7f]*$/.test(keys[0])) return false;
  return safeEqual(keys[0], ctx.server.tuneKey);
}

function reply(req, res, code, body, kind = "text/plain; charset=utf-8") {
  if (res.headersSent) {
    res.end();
    return;
  }
  const data = Buffer.isBuffer(body) ? body : Buffer.from(String(body), "utf8");
  res.statusCode = code;
  res.setHeader("Content-Type", kind);
  res.setHeader("Content-Length", String(data.length));
  if (req.method === "HEAD") res.end();
  else res.end(data);
}

function splitQuery(url) {
  const question = url.indexOf("?");
  return question < 0 ? [url, ""] : [url.slice(0, question), url.slice(question)];
}

function mimeFor(file) {
  return MIME[path.extname(file).toLowerCase()] || "application/octet-stream";
}

async function resolveStaticFile(paths, rawUrl) {
  let outReal;
  try {
    outReal = await fsp.realpath(paths.outDir);
  } catch {
    return null;
  }
  if (!within(paths.rootReal, outReal)) return null;
  const [rawPath, query] = splitQuery(rawUrl);
  if (!rawPath.startsWith("/")) return null;
  let decoded;
  try {
    decoded = decodeURIComponent(rawPath);
  } catch {
    return null;
  }
  if (decoded.includes("\0") || decoded.includes("\\")) return null;
  const segments = [];
  for (const part of decoded.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") return null;
    segments.push(part);
  }
  const candidate = path.join(outReal, ...segments);
  if (!within(outReal, candidate)) return null;
  let real;
  try {
    real = await fsp.realpath(candidate);
  } catch {
    return null;
  }
  if (!within(outReal, real)) return null;
  let stat;
  try {
    stat = await fsp.stat(real);
  } catch {
    return null;
  }
  if (stat.isDirectory()) {
    if (!decoded.endsWith("/")) return { redirect: rawPath + "/" + query };
    const index = path.join(real, "index.html");
    let indexReal;
    try {
      indexReal = await fsp.realpath(index);
    } catch {
      return null;
    }
    if (!within(outReal, indexReal)) return null;
    let indexStat;
    try {
      indexStat = await fsp.stat(indexReal);
    } catch {
      return null;
    }
    if (!indexStat.isFile()) return null;
    return { file: indexReal, contentType: mimeFor(indexReal) };
  }
  if (!stat.isFile()) return null;
  return { file: real, contentType: mimeFor(real) };
}

async function sendFile(req, res, file, { contentType, contentEncoding }) {
  let handle;
  try {
    const flags = fs.constants.O_RDONLY | (fs.constants.O_NOFOLLOW ?? 0);
    handle = await fsp.open(file, flags);
  } catch {
    reply(req, res, 404, "not found");
    return;
  }
  try {
    const stat = await handle.stat();
    if (!stat.isFile()) {
      await handle.close();
      reply(req, res, 404, "not found");
      return;
    }
    const headers = {
      "Content-Type": contentType,
      "Content-Length": String(stat.size),
      "Last-Modified": stat.mtime.toUTCString(),
    };
    if (contentEncoding) headers["Content-Encoding"] = contentEncoding;
    res.writeHead(200, headers);
    if (req.method === "HEAD") {
      await handle.close();
      res.end();
      return;
    }
    await pipeline(handle.createReadStream({ autoClose: true }), res);
  } catch {
    try { await handle.close(); } catch {}
    if (!res.headersSent) reply(req, res, 404, "not found");
    else if (!res.destroyed) res.destroy();
  }
}

async function serveStatic(req, res, paths, rawUrl) {
  const [rawPath] = splitQuery(rawUrl);
  if (rawPath === "/native.wasm" && acceptsGzip(headerValues(req, "accept-encoding").join(","))) {
    const compressed = await resolveStaticFile(paths, "/native.wasm.gz");
    if (compressed && compressed.file) {
      await sendFile(req, res, compressed.file, { contentType: "application/wasm", contentEncoding: "gzip" });
      return;
    }
  }
  const found = await resolveStaticFile(paths, rawUrl);
  if (!found) {
    reply(req, res, 404, "not found");
    return;
  }
  if (found.redirect) {
    res.writeHead(301, { Location: found.redirect, "Content-Length": "0" });
    res.end();
    return;
  }
  await sendFile(req, res, found.file, { contentType: found.contentType });
}

function readTune(paths) {
  return readFileInside(paths, paths.tuneFile);
}

function readVariant(paths, name) {
  if (!NAME_RE.test(name)) return null;
  try {
    return readFileInside(paths, path.join(paths.variantsDir, `${name}.txt`));
  } catch {
    return null;
  }
}

function variantNames(paths) {
  try {
    const directory = dirInside(paths, paths.variantsDir);
    return fs.readdirSync(directory)
      .filter((name) => name.endsWith(".txt"))
      .map((name) => name.slice(0, -4))
      .sort();
  } catch {
    return [];
  }
}

function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function localTimestamp(date) {
  const pad = (number) => String(number).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function readRequestBody(req, size) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let total = 0;
    let settled = false;
    const cleanup = () => {
      req.off("data", onData);
      req.off("end", onEnd);
      req.off("error", onError);
      req.off("aborted", onAborted);
      req.off("close", onClose);
    };
    const finish = (value, error) => {
      if (settled) return;
      settled = true;
      cleanup();
      if (error) reject(error);
      else resolve(value);
    };
    const onData = (chunk) => {
      if (settled) return;
      const remaining = size - total;
      if (remaining <= 0) return;
      if (chunk.length >= remaining) {
        chunks.push(chunk.subarray(0, remaining));
        total = size;
        finish(Buffer.concat(chunks, size));
      } else {
        chunks.push(chunk);
        total += chunk.length;
      }
    };
    const onEnd = () => {
      if (total >= size) finish(Buffer.concat(chunks, total).subarray(0, size));
      else finish(null, new Error("short body"));
    };
    const onError = (error) => finish(null, error);
    const onAborted = () => finish(null, new Error("aborted"));
    const onClose = () => {
      if (!settled && total < size) finish(null, new Error("closed"));
    };
    req.on("data", onData);
    req.on("end", onEnd);
    req.on("error", onError);
    req.on("aborted", onAborted);
    req.on("close", onClose);
    if (req.readableEnded) onEnd();
  });
}

async function handlePost(req, res, rawUrl, ctx) {
  if (ctx.readOnly) {
    req.resume();
    reply(req, res, 404, "not found");
    return;
  }
  if (!canWriteTune(req, ctx)) {
    req.resume();
    reply(req, res, 403, "Open the private tuning link printed by tools/web-dev on this origin");
    return;
  }
  const [pathPart] = splitQuery(rawUrl);
  const rawLength = req.headers["content-length"];
  let size = 0;
  if (rawLength !== undefined) {
    const text = String(Array.isArray(rawLength) ? rawLength[0] : rawLength);
    if (!/^\s*[+-]?\d+\s*$/.test(text)) {
      req.resume();
      reply(req, res, 400, "invalid content length");
      return;
    }
    size = Number(text.trim());
  }
  if (size < 0) {
    req.resume();
    reply(req, res, 400, "invalid content length");
    return;
  }
  if (size > MAX_BODY) {
    req.resume();
    reply(req, res, 413, "too large");
    return;
  }
  let bytes;
  try {
    bytes = size === 0 ? Buffer.alloc(0) : await readRequestBody(req, size);
  } catch {
    reply(req, res, 400, "expected JSON");
    return;
  }
  let body;
  try {
    body = JSON.parse(bytes.length ? bytes.toString("utf8") : "{}");
  } catch {
    reply(req, res, 400, "expected JSON");
    return;
  }
  try {
    if (pathPart === "/tune") {
      // {key: value}: only knobs already in the file, only finite numbers.
      const known = knobs(readTune(ctx.paths));
      if (!isRecord(body) || Object.keys(body).length === 0) {
        reply(req, res, 400, "expected {key: value}");
        return;
      }
      const changes = {};
      for (const [key, value] of Object.entries(body)) {
        if (!Object.hasOwn(known, key) || typeof value !== "number" || !Number.isFinite(value)) {
          const shown = "'" + String(key).replace(/\\/g, "\\\\").replace(/'/g, "\\'") + "'";
          reply(req, res, 400, `bad knob ${shown}`);
          return;
        }
        defineOwn(changes, key, value);
      }
      setKnobsInFile(ctx.paths, changes);
      reply(req, res, 200, "ok");
      return;
    }
    if (pathPart.startsWith("/tune/variants/")) {
      // Saves the knobs that differ from the committed file as a variant.
      const name = pathPart.slice("/tune/variants/".length);
      if (!NAME_RE.test(name)) {
        reply(req, res, 400, "a variant name is lowercase letters, digits and dashes");
        return;
      }
      const base = knobs(ctx.committedTune());
      const now = knobs(readTune(ctx.paths));
      const lines = [];
      if (isRecord(body) && body.about) lines.push(`# ${String(body.about).trim().slice(0, 200)}\n`);
      for (const [key, value] of Object.entries(now)) {
        if (base[key] !== value) lines.push(`${key} = ${number(value)}\n`);
      }
      writeFileAtomicInside(ctx.paths, path.join(ctx.paths.variantsDir, `${name}.txt`), lines.join(""));
      reply(req, res, 200, "ok");
      return;
    }
    if (pathPart === "/tune/note") {
      if (!isRecord(body) || !String(body.text ?? "").trim()) {
        reply(req, res, 400, "empty note");
        return;
      }
      const base = knobs(ctx.committedTune());
      const now = knobs(readTune(ctx.paths));
      const changed = [];
      for (const [key, value] of Object.entries(now)) {
        if (base[key] !== value) changed.push(`\`${key} = ${number(value)}\``);
      }
      const view = String(body.view ?? "").slice(0, 200);
      const variant = String(body.variant || "none").slice(0, 60);
      const entry = `\n## ${localTimestamp(new Date())}, view: ${view}, variant: ${variant}\n\n` +
        `${String(body.text).trim().slice(0, 4000)}\n\n` +
        `Changed from committed: ${changed.join(", ") || "nothing"}\n`;
      appendFileInside(ctx.paths, ctx.paths.notesFile, entry);
      reply(req, res, 200, "ok");
      return;
    }
    reply(req, res, 404, "not found");
  } catch {
    reply(req, res, 500, "write failed");
  }
}

async function handleRequest(req, res, ctx) {
  const rawUrl = req.url || "/";
  const [pathPart] = splitQuery(rawUrl);
  res.setHeader("Cache-Control", "no-store");
  if (pathPart === "/native.wasm") res.setHeader("Vary", "Accept-Encoding");
  const method = req.method || "GET";
  if (method === "POST") {
    await handlePost(req, res, rawUrl, ctx);
    return;
  }
  if (method !== "GET" && method !== "HEAD") {
    req.resume();
    reply(req, res, 501, "unsupported method");
    return;
  }
  if (method === "GET" && !ctx.readOnly) {
    if (pathPart === "/tune") {
      await serveStatic(req, res, ctx.paths, "/tune.html");
      return;
    }
    if (pathPart === "/tune.txt" || pathPart === "/assets/tune.txt") {
      try {
        reply(req, res, 200, readTune(ctx.paths));
      } catch {
        reply(req, res, 500, "could not read tune");
      }
      return;
    }
    if (pathPart === "/tune/committed") {
      reply(req, res, 200, ctx.committedTune());
      return;
    }
    if (pathPart === "/tune/variants") {
      const names = variantNames(ctx.paths);
      reply(req, res, 200, `[${names.map((name) => JSON.stringify(name)).join(", ")}]`, "application/json");
      return;
    }
    if (pathPart.startsWith("/tune/variants/")) {
      const name = pathPart.slice("/tune/variants/".length);
      const text = readVariant(ctx.paths, name);
      if (text !== null) reply(req, res, 200, text);
      else reply(req, res, 404, "no such variant");
      return;
    }
  }
  await serveStatic(req, res, ctx.paths, rawUrl);
}

export function createDevServer({ root = DEFAULT_ROOT, tuneOrigin = null, readOnly = false } = {}) {
  const rootAbs = path.resolve(root);
  let rootReal;
  try {
    rootReal = fs.realpathSync(rootAbs);
  } catch {
    rootReal = rootAbs;
  }
  const paths = {
    rootAbs,
    rootReal,
    outDir: path.join(rootAbs, "target", "web"),
    tuneFile: path.join(rootAbs, "assets", "tune.txt"),
    variantsDir: path.join(rootAbs, "target", "tune-variants"),
    notesFile: path.join(rootAbs, "target", "tune-notes.md"),
  };
  let startingTune = "";
  try {
    if (!readOnly) startingTune = readTune(paths);
  } catch {
    startingTune = "";
  }
  const committedTune = () => {
    const run = spawnSync("git", ["show", "HEAD:assets/tune.txt"], { cwd: rootAbs, encoding: "utf8" });
    if (!run.error && run.status === 0) return run.stdout;
    return startingTune;
  };
  const ctx = {
    paths,
    readOnly: Boolean(readOnly),
    committedTune,
    server: null,
  };
  const server = http.createServer((req, res) => {
    handleRequest(req, res, ctx).catch(() => {
      if (!res.headersSent) reply(req, res, 500, "server error");
      else if (!res.destroyed) res.destroy();
    });
  });
  ctx.server = server;
  server.tuneKey = crypto.randomBytes(32).toString("base64url");
  server.tuneOrigin = tuneOrigin;
  server.readOnly = ctx.readOnly;
  server.root = rootAbs;
  return server;
}
