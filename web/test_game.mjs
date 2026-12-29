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
const ORIGINAL = readFileSync(join(root, "fixtures/saves/dig-economy-0c73355.sav"));

// A window, a canvas and a server. `next()` gives the page one animation frame.
async function openPage(search, { wasm, slots, served = {}, record, observe }) {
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
  await launch(canvas, status, search + "&backend=webgl2", observe);
  assert.equal(status.hidden, true, search + ": " + status.textContent);
  return {
    fetched, status, canvas,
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
  const before = [[AUTOSAVE, ORIGINAL.toString("base64")], ["roadfolk/options.txt", "c2NhbGU9Mg=="]];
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
    const slots = new Map([[AUTOSAVE, ORIGINAL.toString("base64")]]);
    const { seen, record } = watchSheet();
    const page = await openPage("?seed=7", { wasm, slots, record });
    for (let i = 0; i < 3; i++) page.next();
    page.leave();
    assert.equal(seen.green, 0);
    assert.notEqual(slots.get(AUTOSAVE), ORIGINAL.toString("base64"));
    const saved = Buffer.from(slots.get(AUTOSAVE), "base64");
    assert.equal(saved.readUInt32LE(saved.indexOf(0) + 1 + "RFWORLD".length), 2);
    const [meta] = Buffer.from(slots.get(AUTOSAVE), "base64").toString("latin1").split("\0");
    assert.match(meta, /7/);
    return "?seed=7 autosaves when its page goes away";
  },
  async protectedSlots({ wasm }) {
    const manual = "roadfolk/slot1.sav";
    const original = ORIGINAL.toString("base64");
    const damaged = ORIGINAL.subarray(0, -1).toString("base64");
    const future = Buffer.from(ORIGINAL);
    future.writeUInt32LE(3, future.indexOf(0) + 1 + "RFWORLD".length);
    // The manual slot wins the timestamp tie. Failed Continue must leave the autosave alone.
    const slots = new Map([[AUTOSAVE, original], [manual, damaged]]);
    for (const search of ["?continue", "?seed=7&dig-stage=3,4"]) {
      const page = await openPage(search, { wasm, slots });
      page.next();
      page.leave();
      assert.equal(slots.get(AUTOSAVE), original);
      assert.equal(slots.get(manual), damaged);
    }
    slots.set(manual, original);
    const playing = await openPage("?continue", { wasm, slots });
    playing.next();
    // A newer tab replaces the autosave while this game is running.
    slots.set(AUTOSAVE, future.toString("base64"));
    playing.leave();
    assert.equal(slots.get(AUTOSAVE), future.toString("base64"));
    assert.equal(slots.get(manual), original);
    slots.delete(AUTOSAVE);
    const resumed = await openPage("?continue", { wasm, slots });
    resumed.next();
    resumed.leave();
    const upgraded = Buffer.from(slots.get(AUTOSAVE), "base64");
    assert.equal(upgraded.readUInt32LE(upgraded.indexOf(0) + 1 + "RFWORLD".length), 2);
    assert.equal(slots.get(manual), original);
    return "pagehide protects failed resumes, previews and newer autosaves, then saves a resumed v1 game as v2";
  },
  async sampling({ wasm }) {
    const { fieldSchedule } = await import("../tools/webgpu/sampling.js");
    const { counts } = await import("../tools/webgpu/measure.js");
    const { placements } = await import("../tools/webgpu/atlas.js");
    let reference;
    for (const timing of ["split", "together"]) {
      let schedule, ptr, slots;
      const observe = {
        setup({ env }) { schedule = fieldSchedule(env, timing); },
        open(e) {
          ptr = e.blood_alloc(24, 16) >>> 0;
          assert.ok(ptr);
          schedule.next();
        },
        frame(e, id) {
          schedule.next();
          const progress = counts(e, id, ptr);
          if (progress.wanted && progress.models === progress.wanted) {
            slots = placements(e, id).slots;
            e.blood_free(ptr, 24);
          }
        },
      };
      const page = await openPage("?demo&seed=7&warmup=12000&zoom=2.8", { wasm, slots: new Map(), observe });
      await until(page, () => slots, 120, "map models did not finish");
      schedule.finish();
      if (reference) assert.deepEqual(slots, reference, "a different time slice moved the map sprites");
      reference = slots;
      page.leave();
    }
    return "staged map sprites keep their slots when the grain stages finish together or separately";
  },
  async tofu({ wasm }) {
    const search = "?seed=7&demo=economy&warmup=3600&agent";
    const page = await openPage(search, { wasm, slots: new Map() });
    const pending = window.roadfolk.fullState();
    page.next();
    const state = await pending;
    const trades = new Map(state.buildings.map(b => [b.kind, b]));
    assert(trades.has("WildSoybeanGatherer"));
    assert.deepEqual(Object.keys(trades.get("SoybeanFarm").inputs), ["Water"]);
    assert.deepEqual(Object.keys(trades.get("TofuPress").inputs), ["Soybeans", "Water"]);
    for (const ware of ["Soybeans", "TofuBlock"]) {
      assert(state.produced[ware] > 0);
      assert.equal(state.stockTargets[ware], 16);
    }
    assert(!("Meat" in state.stock) && !("Pig" in state.stock));
    page.leave();
    return search + " reports both soybean sources and a working tofu press";
  },
  async demolition({ wasm }) {
    const search = "?seed=7&agent";
    const page = await openPage(search, { wasm, slots: new Map() });
    const snapshot = async () => {
      const pending = window.roadfolk.fullState();
      page.next();
      return await pending;
    };
    const key = (code, label) => {
      window.dispatchEvent(Object.assign(new Event("keydown", { cancelable: true }), { code, key: label, repeat: false }));
      window.dispatchEvent(Object.assign(new Event("keyup", { cancelable: true }), { code, key: label }));
    };
    const move = ({ x, y }) =>
      window.dispatchEvent(Object.assign(new Event("mousemove"), { clientX: x, clientY: y }));
    const mouseEvent = (type, point) => Object.assign(new Event(type, { cancelable: true }), {
      button: 0, clientX: point.x, clientY: point.y,
    });
    const click = point => {
      move(point);
      page.canvas.dispatchEvent(mouseEvent("mousedown", point));
      window.dispatchEvent(mouseEvent("mouseup", point));
    };
    let state = await snapshot();
    assert.equal(state.mode, "map");
    assert.equal(state.panel, "none");
    assert.equal(state.roads.flags, 1);
    assert.equal(state.roads.segments, 0);
    // Put a standalone flag on open ground with the ordinary flag tool.
    key("Digit1", "1");
    const flag = [34, 32];
    const flagPoint = window.roadfolk.screen(...flag);
    assert(flagPoint, "the standalone flag tile is on screen");
    move(flagPoint);
    state = await snapshot();
    assert.equal(state.tool, "flag");
    assert.deepEqual(state.hover, flag);
    assert.equal(state.hoverLegal, true);
    click(flagPoint);
    state = await snapshot();
    assert.equal(state.roads.flags, 2);
    assert.equal(state.roads.segments, 0);
    assert.equal(state.buildings.length, 1);
    key("Digit3", "3");
    move(flagPoint);
    state = await snapshot();
    assert.equal(state.tool, "demolish");
    assert.deepEqual(state.hover, flag);
    assert.equal(state.hoverLegal, true);
    assert.equal(state.confirmingRemoval, false);
    assert.equal(state.roads.flags, 2);
    click(flagPoint);
    state = await snapshot();
    assert.equal(state.confirmingRemoval, true);
    assert.equal(state.roads.flags, 2, "the first click only selects the flag");
    assert.equal(state.roads.segments, 0);
    key("Escape", "Escape");
    state = await snapshot();
    assert.equal(state.tool, "demolish", "Escape only cancels the pending removal");
    assert.equal(state.confirmingRemoval, false);
    assert.equal(state.roads.flags, 2);
    const hq = state.buildings.find(building => building.kind === "Headquarters").tile;
    const hqPoint = window.roadfolk.screen(...hq);
    assert(hqPoint, "the headquarters tile is on screen");
    click(flagPoint);
    state = await snapshot();
    assert.equal(state.confirmingRemoval, true);
    assert.equal(state.roads.flags, 2);
    // Leaving the flag and clicking it again in the same frame starts a fresh selection.
    move(hqPoint);
    click(flagPoint);
    state = await snapshot();
    assert.equal(state.roads.flags, 2, "leaving for headquarters keeps the flag");
    assert.equal(state.confirmingRemoval, true, "the click selects the flag anew");
    // A left press interrupted by the window losing focus must not confirm.
    move(flagPoint);
    page.canvas.dispatchEvent(mouseEvent("mousedown", flagPoint));
    window.dispatchEvent(new Event("blur"));
    state = await snapshot();
    assert.equal(state.roads.flags, 2, "blur keeps the flag");
    assert.equal(state.tool, "demolish", "Remove is still equipped");
    assert.equal(state.confirmingRemoval, false, "no target is selected");
    // Refocus and verify the ordinary two-click confirmation still works.
    window.dispatchEvent(new Event("focus"));
    click(flagPoint);
    state = await snapshot();
    assert.equal(state.confirmingRemoval, true);
    assert.equal(state.roads.flags, 2);
    click(flagPoint);
    state = await snapshot();
    assert.equal(state.confirmingRemoval, false);
    assert.equal(state.roads.flags, 1);
    assert.equal(state.roads.segments, 0);
    move(hqPoint);
    state = await snapshot();
    assert.deepEqual(state.hover, hq);
    assert.equal(state.hoverLegal, false);
    assert.match(state.hoverReason, /Headquarters/);
    assert.equal(state.confirmingRemoval, false);
    page.leave();
    return search + " confirms and cancels demolition of a flag, and refuses headquarters";
  },
  async capture({ wasm, search }) {
    const { slots, check } = lockedSlots(search);
    const page = await openPage(search, { wasm, slots });
    for (let i = 0; i < 3; i++) page.next();
    page.leave();
    check();
    return search + " leaves the browser's saves alone";
  },
  async walkCapture({ wasm }) {
    const search = "?seed=7&walk&agent&look-at=56,44&circle=0,4.5&look-up=27&dig-stage=3,4&screenshot=x";
    const { slots, check } = lockedSlots(search);
    let walkDrawn = false;
    const record = ([call, location]) => {
      if (call === "uniform1fv" && location?.name === "Strength") walkDrawn = true;
    };
    const page = await openPage(search, { wasm, slots, record });
    page.next();
    assert(walkDrawn, "fixed-step capture must start on foot on the first frame");
    // The upper shaft is visible and in reach, above the old collision circle.
    const { player, ruins } = window.roadfolk.state();
    assert.deepEqual(player.facing, [56, 44]);
    assert.deepEqual(ruins[player.facingRuin].tile, player.facing);
    page.leave();
    check();
    return search + " starts on foot on the first frame";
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
      { name: "play" }, { name: "protectedSlots" }, { name: "sampling" }, { name: "tune" }, { name: "walkCapture" }, { name: "demolition" }, { name: "tofu" },
      { name: "capture", search: "?seed=7&dig-stage=3,4&look-at=56,44&zoom=3" },
      { name: "lineup", search: "?lineup&kinds=DigSite&zoom=5", wanted: [] },
      { name: "lineup", search: "?lineup&kinds=Harbour&zoom=5", wanted: [] },
      { name: "lineup", search: "?lineup&kinds=WildSoybeanGatherer,SoybeanFarm,TofuPress", wanted: ["wild_soybean_gatherer", "soybean_farm", "tofu_press"] },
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
