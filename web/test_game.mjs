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

const cases = {
  // What the captures must not do, so that they can't pass by never saving anywhere.
  async play({ wasm }) {
    const slots = new Map([[AUTOSAVE, "b2xk"]]);
    const page = await openPage("?seed=7", { wasm, slots });
    for (let i = 0; i < 3; i++) page.next();
    page.leave();
    assert.notEqual(slots.get(AUTOSAVE), "b2xk");
    const [meta] = Buffer.from(slots.get(AUTOSAVE), "base64").toString("latin1").split("\0");
    assert.match(meta, /7/);
    return "?seed=7 autosaves when its page goes away";
  },
  async capture({ wasm, search }) {
    const before = [[AUTOSAVE, "b2xk"], ["roadfolk/options.txt", "c2NhbGU9Mg=="]];
    const slots = new Map(before);
    for (const name of ["set", "delete"]) slots[name] = key => assert.fail(search + " touched " + key);
    const page = await openPage(search, { wasm, slots });
    for (let i = 0; i < 3; i++) page.next();
    page.leave();
    assert.deepEqual([...slots], before);
    return search + " leaves the browser's saves alone";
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
    async function until(ok, seconds, what) {
      for (const end = performance.now() + seconds * 1000; !ok();) {
        assert(performance.now() < end, what);
        page.next();
        await new Promise(resolve => setTimeout(resolve, 1));
      }
    }
    await until(() => strength !== undefined, 40, "never got on foot");
    const first = strength;
    const changed = text.replace(/^contact\.alpha = 0\.31/m, "contact.alpha = 0.62");
    assert.notEqual(changed, text);
    served[name] = changed;
    await until(() => strength !== first, 5, "the slider never reached the game");
    assert(Math.abs(strength / first - 2) < 0.001, `${first} became ${strength}`);
    // An empty file, as while it is being written, changes nothing.
    served[name] = "";
    const polls = page.fetched.length;
    await until(() => page.fetched.length >= polls + 2, 5, "stopped polling");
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
      { name: "play" }, { name: "tune" },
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
