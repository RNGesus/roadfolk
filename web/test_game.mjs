// Plays the real nativeweb module through launch(), with a mock GL driver and a page that is only as
// large as the host needs. ROADFOLK_WASM names a module that is already built. Otherwise this builds one.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";

import { mockGL } from "./mock_gl.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const AUTOSAVE = "roadfolk/autosave.sav";

// A window, a canvas and a server. `next()` gives the page one animation frame.
async function openPage(search, { wasm, slots, served = {}, record }) {
  const queue = new Map();
  let ids = 0;
  const win = new EventTarget(), canvas = new EventTarget(), status = { textContent: "", hidden: false };
  Object.assign(win, {
    devicePixelRatio: 1, innerWidth: 320, innerHeight: 200,
    localStorage: {
      getItem: key => slots.get(key) ?? null,
      setItem: (key, value) => slots.set(key, value),
      removeItem: key => slots.delete(key),
    },
  });
  const gl = mockGL(() => record ?? (() => {}));
  Object.assign(canvas, {
    ownerDocument: { defaultView: win }, clientWidth: 320, clientHeight: 200, focus() {}, getContext: () => gl,
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 320, height: 200, right: 320, bottom: 200 }),
  });
  const fetched = [];
  Object.assign(globalThis, {
    window: win, devicePixelRatio: 1,
    requestAnimationFrame: callback => { queue.set(++ids, callback); return ids; },
    cancelAnimationFrame: id => queue.delete(id),
    fetch: async (url, options) => {
      const { pathname } = new URL(url);
      const name = pathname.slice(pathname.indexOf("/assets/") + 1);
      if (pathname.endsWith(".wasm")) return new Response(readFileSync(wasm));
      fetched.push({ name, cache: options?.cache });
      if (served[name] === null) return new Response("", { status: 404 });
      return new Response(served[name] ?? readFileSync(join(root, name)));
    },
  });
  const { launch } = await import("./host.js");
  await launch(canvas, status, search);
  assert.equal(status.hidden, true, search + ": " + status.textContent);
  return {
    fetched, status,
    next() {
      const [[id, callback]] = queue;
      queue.delete(id);
      callback();
      assert.equal(status.hidden, true, search + ": " + status.textContent);
    },
    leave() {
      win.dispatchEvent(Object.assign(new Event("pagehide"), { persisted: false }));
      assert.equal(status.textContent, "Roadfolk closed");
      assert.equal(queue.size, 0);
    },
  };
}

// Slots that nothing may change.
function lockedSlots(what) {
  const before = [[AUTOSAVE, "b2xk"], ["roadfolk/options.txt", "c2NhbGU9Mg=="]];
  const slots = new Map(before);
  for (const name of ["set", "delete"]) slots[name] = key => assert.fail(what + " touched " + key);
  return { slots, check: () => assert.deepEqual([...slots], before) };
}

// Notes whether the screen was cleared in the green of the comparison sheet, and the sizes of all
// pictures that went into a texture.
function watchSheet() {
  const seen = { green: 0, uploads: [] };
  const green = [112, 136, 64, 255];
  return { seen, record([call, ...args]) {
    if (call === "clearColor" && args.every((v, i) => Math.abs(v * 255 - green[i]) < 0.1)) seen.green++;
    if (call === "texSubImage2D") seen.uploads.push(args[4] + "x" + args[5]);
  } };
}

async function until(page, ok, seconds, what) {
  for (const end = performance.now() + seconds * 1000; !ok();) {
    assert(performance.now() < end, what);
    page.next();
    await new Promise(resolve => setTimeout(resolve, 1));
  }
}

const cases = {
  // What the captures must not do, so that they can't pass by never saving anywhere.
  async play({ wasm }) {
    const slots = new Map([[AUTOSAVE, "b2xk"]]);
    const { seen, record } = watchSheet();
    const page = await openPage("?seed=7", { wasm, slots, record });
    for (let i = 0; i < 3; i++) page.next();
    page.leave();
    assert.equal(seen.green, 0);
    assert.notEqual(slots.get(AUTOSAVE), "b2xk");
    const [meta] = Buffer.from(slots.get(AUTOSAVE), "base64").toString("latin1").split("\0");
    assert.match(meta, /7/);
    return "?seed=7 autosaves when its page goes away";
  },
  async capture({ wasm, search }) {
    const { slots, check } = lockedSlots(search);
    const page = await openPage(search, { wasm, slots });
    for (let i = 0; i < 3; i++) page.next();
    page.leave();
    check();
    return search + " leaves the browser's saves alone";
  },
  // The comparison sheet, not the menu. A painting that can't be had doesn't stop it.
  async lineup({ wasm, search, wanted, missing = [] }) {
    const { slots, check } = lockedSlots(search);
    const { seen, record } = watchSheet();
    const path = file => "assets/buildings/sprites/illustrated/" + file + ".png";
    const served = Object.fromEntries(missing.map(file => [path(file), null]));
    const page = await openPage(search, { wasm, slots, served, record });
    assert.deepEqual(page.fetched.map(f => f.name).filter(name => name.includes("illustrated")),
      [...wanted, ...missing].map(path));
    for (const file of wanted) {
      const png = readFileSync(join(root, path(file)));
      const size = [16, 20].map(at => png.readUInt32BE(at) + 16).join("x"); // With its gutter.
      assert(seen.uploads.includes(size), `${search} has no ${file} of ${size}`);
    }
    for (let i = 1; i <= 3; i++) {
      page.next();
      assert.equal(seen.green, i);
    }
    page.leave();
    check();
    return search + (missing.length ? " without " + missing : "") + " shows the comparison sheet";
  },
  async digs({ wasm }) {
    const name = "assets/tune.txt";
    const text = readFileSync(join(root, name), "utf8");
    const served = { [name]: text };
    const { slots, check } = lockedSlots("tuning digs");
    const { seen, record } = watchSheet();
    const page = await openPage("?lineup&kinds=DigSite&zoom=5&tune", { wasm, slots, served, record });
    page.next();
    const baked = seen.uploads.length;
    // Looking at the same file again bakes nothing.
    const polls = page.fetched.length;
    await until(page, () => page.fetched.length >= polls + 3, 5, "never polled");
    assert.equal(seen.uploads.length, baked);
    served[name] = text.replace(/^dig\.depth = 0\.74/m, "dig.depth = 0.5");
    assert.notEqual(served[name], text);
    await until(page, () => seen.uploads.length > baked, 5, "the slider never reached the digs");
    const again = seen.uploads.length;
    page.next();
    assert.equal(seen.uploads.length, again);
    page.leave();
    check();
    return "?lineup&kinds=DigSite&tune bakes the digs again when dig.depth changes";
  },
  async tune({ wasm }) {
    const name = "assets/tune.txt";
    const text = readFileSync(join(root, name), "utf8");
    const served = { [name]: text };
    let strength;
    // How dark the shade under walkers is: contact.alpha by daylight.
    const record = ([call, location, data, start]) => {
      if (call === "uniform1fv" && location?.name === "Strength") strength = data[start];
    };
    const page = await openPage("?seed=7&walk&tune", { wasm, slots: new Map(), served, record });
    await until(page, () => strength !== undefined, 40, "never got on foot");
    const first = strength;
    const changed = text.replace(/^contact\.alpha = 0\.31/m, "contact.alpha = 0.62");
    assert.notEqual(changed, text);
    served[name] = changed;
    await until(page, () => strength !== first, 5, "the slider never reached the game");
    assert(Math.abs(strength / first - 2) < 0.001, `${first} became ${strength}`);
    // An empty file, as while it is being written, changes nothing.
    served[name] = "";
    const polls = page.fetched.length;
    await until(page, () => page.fetched.length >= polls + 2, 5, "stopped polling");
    assert(Math.abs(strength / first - 2) < 0.001);
    const looks = page.fetched.filter(f => f.cache);
    assert(looks.length > 2 && looks.every(f => f.name === name && f.cache === "no-store"));
    page.leave();
    const last = page.fetched.length;
    await new Promise(resolve => setTimeout(resolve, 700));
    assert.equal(page.fetched.length, last);
    return "?tune turns a running game's knobs, and stops with the page";
  },
};

if (!isMainThread) {
  parentPort.postMessage(await cases[workerData.name](workerData));
} else {
  const cwd = mkdtempSync(join(tmpdir(), "roadfolk-game-"));
  try {
    let wasm = process.env.ROADFOLK_WASM;
    if (!wasm) {
      wasm = join(cwd, "native.wasm");
      execFileSync("blood", ["build", "nativeweb", "--target", "wasm32-unknown-unknown",
        "--emit", "cdylib", "--release", "-o", wasm], { cwd: root, stdio: "inherit" });
    }
    const jobs = [
      { name: "play" }, { name: "tune" }, { name: "digs" },
      { name: "lineup", search: "?lineup&kinds=DigSite&zoom=5", wanted: [] },
      { name: "lineup", search: "?lineup&kinds=Bakery,Well&zoom=6", wanted: ["bakery", "well"] },
      { name: "lineup", search: "?lineup&kinds=Bakery,Well&zoom=6", wanted: ["bakery"], missing: ["well"] },
      { name: "lineup", search: "?lineup&nature&zoom=2.8", wanted: ["oak", "pine", "stones", "wheat"] },
      { name: "lineup", search: "?lineup&kinds=Well&screenshot=x", wanted: ["well"] },
      { name: "capture", search: "?seed=7&screenshot=x" }, { name: "capture", search: "?seed=7&bench-frames=1" },
    ];
    const results = await Promise.allSettled(jobs.map(job => new Promise((resolve, reject) => {
      const worker = new Worker(new URL(import.meta.url), { workerData: { ...job, wasm } });
      worker.once("message", resolve);
      worker.once("error", reject);
      worker.once("exit", code => reject(new Error(`${job.search ?? job.name} ended with ${code}`)));
    })));
    for (const r of results) if (r.status === "fulfilled") console.log("PASS " + r.value);
    const failed = results.filter(r => r.status === "rejected").map(r => r.reason);
    if (failed.length) throw failed.length === 1 ? failed[0] : new AggregateError(failed, "game tests failed");
  } finally {
    rmSync(cwd, { force: true, recursive: true });
  }
}
