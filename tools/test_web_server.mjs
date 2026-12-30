import assert from "node:assert/strict";
import fs from "node:fs";
import http from "node:http";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { gunzipSync, gzipSync } from "node:zlib";
import { createDevServer } from "./web-server.mjs";

function tempRoot(t, prefix) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  return root;
}

async function startServer(t, { root, tuneOrigin = null, readOnly = false }) {
  const server = createDevServer({ root, tuneOrigin, readOnly });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  t.after(async () => {
    await new Promise((resolve) => {
      server.close(() => resolve());
      server.closeAllConnections?.();
    });
  });
  const port = server.address().port;
  return { server, port, tuneKey: server.tuneKey, origin: `http://127.0.0.1:${port}` };
}

function makeTuneRoot(t, text = "test.size = 1\n") {
  const root = tempRoot(t, "roadfolk-web-tune-");
  fs.mkdirSync(path.join(root, "assets"), { recursive: true });
  fs.writeFileSync(path.join(root, "assets", "tune.txt"), text);
  return root;
}

function request(port, method, urlPath, { body, headers = {} } = {}) {
  return new Promise((resolve, reject) => {
    const payload = body === undefined
      ? null
      : Buffer.isBuffer(body)
        ? body
        : Buffer.from(typeof body === "string" ? body : JSON.stringify(body), "utf8");
    const sent = { ...headers };
    if (payload && !Object.keys(sent).some((name) => name.toLowerCase() === "content-length")) {
      sent["Content-Length"] = String(payload.length);
    }
    if (!Object.keys(sent).some((name) => name.toLowerCase() === "connection")) sent.Connection = "close";
    const req = http.request({
      host: "127.0.0.1",
      port,
      method,
      path: urlPath,
      headers: sent,
      agent: false,
    }, (res) => {
      const chunks = [];
      res.on("data", (chunk) => chunks.push(chunk));
      res.on("end", () => {
        const buffer = Buffer.concat(chunks);
        const lower = {};
        for (const [name, value] of Object.entries(res.headers)) lower[name.toLowerCase()] = value;
        resolve({ status: res.statusCode, headers: lower, body: buffer, text: buffer.toString("utf8") });
      });
    });
    req.on("error", reject);
    if (payload) req.write(payload);
    req.end();
  });
}

function rawRequest(port, text) {
  return new Promise((resolve, reject) => {
    const socket = net.createConnection({ host: "127.0.0.1", port });
    const chunks = [];
    socket.setTimeout(5000, () => socket.destroy(new Error("raw request timed out")));
    socket.on("connect", () => socket.write(text));
    socket.on("data", (chunk) => chunks.push(chunk));
    socket.on("error", reject);
    socket.on("end", () => {
      const raw = Buffer.concat(chunks).toString("utf8");
      const split = raw.indexOf("\r\n\r\n");
      const head = split < 0 ? raw : raw.slice(0, split);
      const body = split < 0 ? "" : raw.slice(split + 4);
      const lines = head.split("\r\n");
      const status = Number(lines[0].split(" ")[1]);
      const headers = {};
      for (const line of lines.slice(1)) {
        const colon = line.indexOf(":");
        if (colon > 0) headers[line.slice(0, colon).toLowerCase()] = line.slice(colon + 1).trim();
      }
      resolve({ status, headers, body });
    });
  });
}

function rawPost(port, headerLines, body) {
  const payload = Buffer.from(body, "utf8");
  const lines = [
    "POST /tune HTTP/1.1",
    ...headerLines,
    `Content-Length: ${payload.length}`,
    "Connection: close",
    "",
    body,
  ];
  return rawRequest(port, lines.join("\r\n"));
}

async function postTune(port, urlPath, body, { key, origin } = {}) {
  const headers = {};
  if (key !== undefined && key !== null) headers["X-Roadfolk-Tune-Key"] = key;
  if (origin !== undefined && origin !== null) headers.Origin = origin;
  return request(port, "POST", urlPath, { body, headers });
}

function makeDeliveryRoot(t) {
  const root = tempRoot(t, "roadfolk-web-delivery-");
  const out = path.join(root, "target", "web");
  fs.mkdirSync(out, { recursive: true });
  fs.mkdirSync(path.join(root, "assets"), { recursive: true });
  fs.writeFileSync(path.join(root, "assets", "tune.txt"), "test.size = 1\n");
  const bytes = Buffer.from(Array.from({ length: 256 }, (_, index) => index));
  const raw = Buffer.concat([Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]), bytes, bytes, bytes, bytes]);
  fs.writeFileSync(path.join(out, "native.wasm"), raw);
  const compressed = gzipSync(raw, { level: 6 });
  fs.writeFileSync(path.join(out, "native.wasm.gz"), compressed);
  return { root, out, raw, compressed };
}

test("tuning writes require both key and origin", async (t) => {
  const root = makeTuneRoot(t);
  const { port, tuneKey, origin } = await startServer(t, { root, tuneOrigin: "https://preview.example" });
  const routes = [
    ["/tune", { "test.size": 2 }],
    ["/tune/variants/demo", {}],
    ["/tune/note", { text: "hi" }],
  ];
  for (const [route, body] of routes) {
    for (const [key, suppliedOrigin] of [
      [null, origin],
      ["wrong", origin],
      ["é", origin],
      [tuneKey, null],
      [tuneKey, "null"],
      [tuneKey, "http://elsewhere.example"],
      [tuneKey, origin.replace("http:", "https:")],
    ]) {
      const response = await postTune(port, route, body, { key, origin: suppliedOrigin });
      assert.equal(response.status, 403, `${route} key=${key} origin=${suppliedOrigin}`);
    }
  }
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"), "test.size = 1\n");
  assert.equal(fs.existsSync(path.join(root, "target", "tune-variants")), false);
  assert.equal(fs.existsSync(path.join(root, "target", "tune-notes.md")), false);
});

test("authenticated writes update tune, variants and notes; reads are public", async (t) => {
  const root = makeTuneRoot(t);
  const { port, tuneKey, origin } = await startServer(t, { root, tuneOrigin: "https://preview.example" });
  for (const [route, body] of [
    ["/tune", { "test.size": 2 }],
    ["/tune/variants/demo", {}],
    ["/tune/note", { text: "hi", view: "demo", variant: "demo" }],
  ]) {
    const response = await postTune(port, route, body, { key: tuneKey, origin });
    assert.equal(response.status, 200, route);
  }
  assert.deepEqual([(await request(port, "GET", "/tune.txt")).status, (await request(port, "GET", "/tune.txt")).text],
    [200, "test.size = 2\n"]);
  assert.deepEqual([(await request(port, "GET", "/assets/tune.txt")).status, (await request(port, "GET", "/assets/tune.txt")).text],
    [200, "test.size = 2\n"]);
  assert.equal((await request(port, "GET", "/tune/committed")).text, "test.size = 1\n");
  assert.deepEqual(JSON.parse((await request(port, "GET", "/tune/variants")).text), ["demo"]);
  assert.equal((await request(port, "GET", "/tune/variants/demo")).text, "test.size = 2\n");
  assert.equal((await request(port, "GET", "/tune/variants/missing")).status, 404);
  assert.equal(fs.readFileSync(path.join(root, "target", "tune-variants", "demo.txt"), "utf8"), "test.size = 2\n");
  const notes = fs.readFileSync(path.join(root, "target", "tune-notes.md"), "utf8");
  assert.match(notes, /view: demo, variant: demo/);
  assert.match(notes, /`test\.size = 2`/);
});

test("configured proxy origin still requires a valid key", async (t) => {
  const root = makeTuneRoot(t);
  const { port, tuneKey } = await startServer(t, { root, tuneOrigin: "https://preview.example" });
  const write = (key) => postTune(port, "/tune", { "test.size": 2 }, { key, origin: "https://preview.example" });
  assert.equal((await write(null)).status, 403);
  assert.equal((await write(tuneKey)).status, 200);
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"), "test.size = 2\n");
});

test("duplicate auth headers and bad origins are rejected", async (t) => {
  const root = makeTuneRoot(t);
  const { port, tuneKey, origin } = await startServer(t, { root, tuneOrigin: "https://preview.example" });
  const goodKey = `X-Roadfolk-Tune-Key: ${tuneKey}`;
  const goodOrigin = `Origin: ${origin}`;
  const goodHost = `Host: 127.0.0.1:${port}`;
  const body = '{"test.size":2}';

  for (const headerLines of [
    [goodHost, goodHost, goodOrigin, goodKey],
    [goodHost, goodOrigin, goodOrigin, goodKey],
    [goodHost, goodOrigin, goodKey, goodKey],
  ]) {
    const response = await rawPost(port, headerLines, body);
    assert.equal(response.status, 403);
  }
  for (const badOrigin of [
    `${origin}/`,
    `http://127.0.0.1:${port + 1}`,
    `http://user@127.0.0.1:${port}`,
    "https://preview.example.evil",
  ]) {
    const response = await postTune(port, "/tune", { "test.size": 2 }, { key: tuneKey, origin: badOrigin });
    assert.equal(response.status, 403, badOrigin);
  }
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"), "test.size = 1\n");

  const accepted = await rawPost(port, [
    "Host: EXAMPLE.TEST:80",
    "Origin: http://example.test",
    goodKey,
  ], '{"test.size":4}');
  assert.equal(accepted.status, 200);
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"), "test.size = 4\n");
});

test("readOnly disables all dynamic tune endpoints and writes but not static delivery", async (t) => {
  const root = tempRoot(t, "roadfolk-web-readonly-");
  fs.mkdirSync(path.join(root, "assets"), { recursive: true });
  fs.writeFileSync(path.join(root, "assets", "tune.txt"), "test.size = 9\n");
  const out = path.join(root, "target", "web");
  fs.mkdirSync(path.join(out, "assets"), { recursive: true });
  fs.writeFileSync(path.join(out, "index.html"), "home");
  fs.writeFileSync(path.join(out, "tune.html"), "tune page");
  fs.writeFileSync(path.join(out, "assets", "tune.txt"), "built\n");
  const bytes = Buffer.from(Array.from({ length: 128 }, (_, index) => index));
  const raw = Buffer.concat([Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]), bytes]);
  fs.writeFileSync(path.join(out, "native.wasm"), raw);
  const compressed = gzipSync(raw, { level: 6 });
  fs.writeFileSync(path.join(out, "native.wasm.gz"), compressed);

  const { port, tuneKey, origin } = await startServer(t, { root, tuneOrigin: "https://preview.example", readOnly: true });
  for (const route of ["/tune.txt", "/tune/committed", "/tune/variants", "/tune/variants/demo", "/tune"]) {
    assert.equal((await request(port, "GET", route)).status, 404, route);
  }
  assert.equal((await request(port, "GET", "/tune.html")).text, "tune page");
  const index = await request(port, "GET", "/index.html");
  assert.equal(index.text, "home");
  assert.equal(index.headers["cache-control"], "no-store");
  const built = await request(port, "GET", "/assets/tune.txt");
  assert.equal(built.status, 200);
  assert.equal(built.text, "built\n");

  const gzip = await request(port, "GET", "/native.wasm", { headers: { "Accept-Encoding": "gzip" } });
  assert.equal(gzip.status, 200);
  assert.equal(gzip.headers["content-encoding"], "gzip");
  assert.deepEqual(gzip.body, compressed);
  const head = await request(port, "HEAD", "/native.wasm", { headers: { "Accept-Encoding": "gzip" } });
  assert.equal(head.status, 200);
  assert.equal(head.headers["content-encoding"], "gzip");
  assert.equal(head.headers["content-length"], String(compressed.length));
  assert.equal(head.body.length, 0);

  for (const [route, body] of [
    ["/tune", { "test.size": 2 }],
    ["/tune/variants/demo", {}],
    ["/tune/note", { text: "hi" }],
  ]) {
    assert.equal((await postTune(port, route, body, { key: tuneKey, origin })).status, 404, route);
  }
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"), "test.size = 9\n");
  assert.equal(fs.existsSync(path.join(root, "target", "tune-variants")), false);
  assert.equal(fs.existsSync(path.join(root, "target", "tune-notes.md")), false);
});

test("gzip response round trips for GET and HEAD with query", async (t) => {
  const { root, raw, compressed } = makeDeliveryRoot(t);
  const { port } = await startServer(t, { root });
  for (const method of ["GET", "HEAD"]) {
    for (const accept of ["gzip", "br, gzip;q=0.5", "GZIP"]) {
      const response = await request(port, method, "/native.wasm?v=123", { headers: { "Accept-Encoding": accept } });
      assert.equal(response.status, 200, `${method} ${accept}`);
      assert.equal(response.headers["content-type"], "application/wasm");
      assert.equal(response.headers["content-encoding"], "gzip");
      assert.equal(response.headers["content-length"], String(compressed.length));
      assert.equal(response.headers["vary"], "Accept-Encoding");
      assert.equal(response.headers["cache-control"], "no-store");
      if (method === "GET") {
        assert.deepEqual(response.body, compressed);
        assert.deepEqual(gunzipSync(response.body), raw);
      } else {
        assert.equal(response.body.length, 0);
      }
    }
  }
});

test("raw fallback for other clients and q=0", async (t) => {
  const { root, raw } = makeDeliveryRoot(t);
  const { port } = await startServer(t, { root });
  for (const accept of [undefined, "", "identity", "br", "gzip;q=0", "gzip; q=0.0", "br, gzip;q=0"]) {
    const headers = accept === undefined ? {} : { "Accept-Encoding": accept };
    const response = await request(port, "GET", "/native.wasm?v=9", { headers });
    assert.equal(response.status, 200, String(accept));
    assert.equal(response.headers["content-type"], "application/wasm");
    assert.equal(response.headers["content-encoding"], undefined);
    assert.equal(response.headers["content-length"], String(raw.length));
    assert.equal(response.headers["vary"], "Accept-Encoding");
    assert.deepEqual(response.body, raw);
  }
  const head = await request(port, "HEAD", "/native.wasm", { headers: { "Accept-Encoding": "gzip;q=0" } });
  assert.equal(head.status, 200);
  assert.equal(head.headers["content-encoding"], undefined);
  assert.equal(head.headers["content-length"], String(raw.length));
  assert.equal(head.body.length, 0);
});

test("missing gzip sidecar falls back to raw", async (t) => {
  const { root, out, raw } = makeDeliveryRoot(t);
  const { port } = await startServer(t, { root });
  fs.unlinkSync(path.join(out, "native.wasm.gz"));
  for (const method of ["GET", "HEAD"]) {
    const response = await request(port, method, "/native.wasm", { headers: { "Accept-Encoding": "gzip" } });
    assert.equal(response.status, 200, method);
    assert.equal(response.headers["content-type"], "application/wasm");
    assert.equal(response.headers["content-encoding"], undefined);
    assert.equal(response.headers["content-length"], String(raw.length));
    assert.equal(response.headers["vary"], "Accept-Encoding");
    assert.deepEqual(response.body, method === "GET" ? raw : Buffer.alloc(0));
  }
});

test("tuning page and live asset routes are preserved", async (t) => {
  const { root, out } = makeDeliveryRoot(t);
  fs.writeFileSync(path.join(out, "tune.html"), "tuning");
  const { port } = await startServer(t, { root });
  assert.equal((await request(port, "GET", "/tune")).text, "tuning");
  const live = await request(port, "GET", "/assets/tune.txt");
  assert.equal(live.status, 200);
  assert.equal(live.text, "test.size = 1\n");
  assert.equal(live.headers["content-type"], "text/plain; charset=utf-8");
  const route = await request(port, "GET", "/tune.txt?x=1", { headers: { "Accept-Encoding": "gzip" } });
  assert.equal(route.status, 200);
  assert.equal(route.text, "test.size = 1\n");
  assert.equal(route.headers["content-type"], "text/plain; charset=utf-8");
  assert.equal(route.headers["content-encoding"], undefined);
  assert.equal(route.headers["vary"], undefined);
});

test("static paths are confined and traversal or symlinks cannot escape target/web", async (t) => {
  const { root, out } = makeDeliveryRoot(t);
  fs.writeFileSync(path.join(root, "secret.txt"), "secret");
  fs.writeFileSync(path.join(out, "inside.txt"), "inside");
  fs.writeFileSync(path.join(out, "index.html"), "home");
  fs.mkdirSync(path.join(out, "sub"));
  fs.writeFileSync(path.join(out, "sub", "index.html"), "sub home");
  fs.symlinkSync(path.join(root, "secret.txt"), path.join(out, "leak.txt"));
  fs.symlinkSync(root, path.join(out, "leakdir"));
  const { port } = await startServer(t, { root });

  for (const route of [
    "/../secret.txt",
    "/%2e%2e/secret.txt",
    "/assets/../../secret.txt",
    "/%2e%2e%2fsecret.txt",
    "/sub/..%2f..%2fsecret.txt",
    "/%2e%2e%5csecret.txt",
    "/leak.txt",
    "/leakdir/secret.txt",
    "/%zz",
  ]) {
    const response = await request(port, "GET", route);
    assert.equal(response.status, 404, route);
    assert.equal(response.text.includes("secret"), false, route);
  }
  assert.equal((await request(port, "GET", "/inside.txt")).text, "inside");
  assert.equal((await request(port, "GET", "/index.html")).text, "home");
  const redirect = await request(port, "GET", "/sub");
  assert.equal(redirect.status, 301);
  assert.equal(redirect.headers.location, "/sub/");
  assert.equal((await request(port, "GET", "/sub/")).text, "sub home");
  const head = await request(port, "HEAD", "/inside.txt");
  assert.equal(head.status, 200);
  assert.equal(head.headers["content-length"], "6");
  assert.equal(head.body.length, 0);
});

test("tuning writes validate payloads, round int knobs and keep comment columns", async (t) => {
  const initial = "# tune\ntest.size = 1    # 0..5 int size\ntest.alpha = 1.5 # 0..2 alpha\n";
  const root = makeTuneRoot(t, initial);
  const { port, tuneKey, origin } = await startServer(t, { root });
  const auth = { key: tuneKey, origin };

  let response = await postTune(port, "/tune", { "test.size": 2.5, "test.alpha": 0.25 }, auth);
  assert.equal(response.status, 200);
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"),
    "# tune\ntest.size = 2    # 0..5 int size\ntest.alpha = 0.25 # 0..2 alpha\n");

  for (const [route, body] of [
    ["/tune", {}],
    ["/tune", { bogus: 1 }],
    ["/tune", { "test.size": "1" }],
    ["/tune", { "test.size": null }],
    ["/tune", null],
    ["/tune/variants/Bad_Name", {}],
    ["/tune/variants/demo", { about: "layout" }],
    ["/tune/note", { text: "   " }],
    ["/missing", {}],
  ]) {
    response = await postTune(port, route, body, auth);
    const expected = route === "/tune/variants/demo" ? 200
      : route === "/missing" ? 404
        : 400;
    assert.equal(response.status, expected, `${route} ${JSON.stringify(body)}`);
  }
  response = await request(port, "POST", "/tune", {
    body: "{",
    headers: { Origin: origin, "X-Roadfolk-Tune-Key": tuneKey },
  });
  assert.equal(response.status, 400);
  response = await request(port, "POST", "/tune", {
    body: "x".repeat(65537),
    headers: { Origin: origin, "X-Roadfolk-Tune-Key": tuneKey },
  });
  assert.equal(response.status, 413);
  const variant = await request(port, "GET", "/tune/variants/demo");
  assert.equal(variant.text, "# layout\ntest.size = 2\ntest.alpha = 0.25\n");
});

test("tuning writes refuse untrusted symlinks and replace destination links atomically", async (t) => {
  const root = makeTuneRoot(t);
  const outside = path.join(root, "outside.txt");
  fs.writeFileSync(outside, "safe\n");
  const oldTemp = path.join(root, "assets", "tune.txt.tmp");
  fs.symlinkSync(outside, oldTemp);
  const variants = path.join(root, "target", "tune-variants");
  fs.mkdirSync(variants, { recursive: true });
  const variantFile = path.join(variants, "demo.txt");
  fs.symlinkSync(outside, variantFile);
  const notesFile = path.join(root, "target", "tune-notes.md");
  fs.symlinkSync(outside, notesFile);
  const { port, tuneKey, origin } = await startServer(t, { root });
  const auth = { key: tuneKey, origin };

  assert.equal((await postTune(port, "/tune", { "test.size": 3 }, auth)).status, 200);
  assert.equal(fs.readFileSync(outside, "utf8"), "safe\n");
  assert.equal(fs.readFileSync(path.join(root, "assets", "tune.txt"), "utf8"), "test.size = 3\n");

  assert.equal((await postTune(port, "/tune/variants/demo", {}, auth)).status, 200);
  assert.equal(fs.readFileSync(outside, "utf8"), "safe\n");
  assert.equal(fs.lstatSync(variantFile).isSymbolicLink(), false);
  assert.equal(fs.readFileSync(variantFile, "utf8"), "test.size = 3\n");

  const refused = await postTune(port, "/tune/note", { text: "hello" }, auth);
  assert.notEqual(refused.status, 200);
  assert.equal(fs.readFileSync(outside, "utf8"), "safe\n");
  fs.unlinkSync(notesFile);
  assert.equal((await postTune(port, "/tune/note", { text: "hello" }, auth)).status, 200);
  assert.match(fs.readFileSync(notesFile, "utf8"), /hello/);

  const variantsOutside = path.join(root, "outside-variants");
  fs.mkdirSync(variantsOutside);
  fs.rmSync(variants, { recursive: true, force: true });
  fs.symlinkSync(variantsOutside, variants);
  const blocked = await postTune(port, "/tune/variants/other", {}, auth);
  assert.notEqual(blocked.status, 200);
  assert.deepEqual(fs.readdirSync(variantsOutside), []);
});
