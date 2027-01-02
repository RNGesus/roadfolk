// Plays the real nativeweb module through launch(), with a mock WebGPU device and a page that is only as
// large as the host needs. ROADFOLK_WASM overrides the shared release build.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isMainThread, parentPort, workerData } from "node:worker_threads";

import { CATALOGUE } from "../tools/webgpu/measure.js";
import { bakeBridge } from "./bridge.js";
import { mockPlatform } from "./mock_gpu.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const AUTOSAVE = "roadfolk/autosave.sav";
const ORIGINAL = readFileSync(join(root, "fixtures/saves/dig-economy-0c73355.sav"));

// A window, a canvas and a server. `next()` gives the page one animation frame.
async function openPage(search, { wasm, slots, served = {}, record, observe, figures = workerData.figures }) {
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
  let lose, link;
  status.ownerDocument = { createElement: () => link = {} };
  status.append = (...items) => { status.textContent += items.join(""); };
  Object.assign(canvas, {
    ownerDocument: { defaultView: win }, clientWidth: 320, clientHeight: 200, focus() {}, dataset: {},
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
      if (pathname.endsWith(".wasm")) return new Response(typeof wasm === "string" ? readFileSync(wasm) : wasm);
      fetched.push({ name, cache: options?.cache });
      if (served[name] === null) return new Response("", { status: 404 });
      return new Response(served[name] ?? readFileSync(join(root, name)));
    },
  });
  const { launch } = await import("./host.js");
  const reads = new Set();
  if (figures) {
    const cold = figures.size === 0;
    const staged = workerData.name === "sampling";
    const cache = {
      enabled: path => path === "bakes/figures" || path === "bakes/writable",
      read(path) { reads.add(path); return figures.get(path); },
      write(path, bytes) {
        assert.match(path, /^bakes\/figures\/\d+\.bin$/);
        assert(staged ? !figures.has(path) : cold, "a warm figure failed validation");
        figures.set(path, bytes.slice());
      },
    };
    const setup = observe?.setup;
    observe = { ...observe, setup(context) {
      const { env, mem, bakes } = context;
      if (!staged) assert.equal(bakes, null, "captures must bypass persistent storage");
      Object.assign(env, bakeBridge(mem, cache));
      setup?.(context);
    } };
  }
  await launch(canvas, status, search, observe, async (canvas, mem, failed) => {
    lose = () => failed(Error("device lost"));
    const platform = await mockPlatform(canvas, mem, failed, record);
    if (record) {
      const { env } = platform, names = new Map();
      const locate = env.rf_uniform_location, set = env.rf_uniform_floats;
      env.rf_uniform_location = (id, p, n) => {
        const at = locate(id, p, n);
        if (at >= 0) names.set(at, mem.text(p, n));
        return at;
      };
      env.rf_uniform_floats = (at, size, p, n) => {
        if (n === 1) record("uniform", names.get(at), mem.floats[p >>> 2]);
        set(at, size, p, n);
      };
    }
    return platform;
  });
  assert.equal(canvas.dataset.backend, "webgpu", status.textContent);
  assert.equal(status.hidden, true, search + ": " + status.textContent);
  function checkFigures() {
    if (!figures) return;
    assert(figures.size > 0, "capture skipped the figure bank");
    // The staged test stops as soon as the models finish, possibly mid-bank.
    if (workerData.name === "sampling") assert(reads.size > 0, "sampling skipped figure reads");
    else assert.deepEqual(reads, new Set(figures.keys()), "capture must use the complete figure bank");
  }
  return {
    fetched, status, canvas,
    async lose() {
      const log = console.error;
      try {
        console.error = () => {};
        await lose();
      } finally { console.error = log; }
      assert.equal(queue.size, 0);
      assert.equal(win.roadfolk, undefined);
      return link.href;
    },
    async next() {
      // The next animation frame waits for any pending mask to arrive.
      if (!queue.size) await new Promise(resolve => setImmediate(resolve));
      assert.equal(queue.size, 1, status.textContent);
      const [[id, callback]] = queue;
      queue.delete(id);
      callback();
      assert.equal(status.hidden, true, search + ": " + status.textContent);
    },
    leave() {
      checkFigures();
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
  return { seen, record(call, args) {
    if (call === "clear" && args.every((v, i) => Math.abs(v * 255 - green[i]) < 0.1)) seen.green++;
    if (call === "upload") seen.uploads.push(args.join("x"));
  } };
}

async function until(page, ok, seconds, what) {
  for (const end = performance.now() + seconds * 1000; !ok();) {
    assert(performance.now() < end, what);
    await page.next();
    await new Promise(resolve => setTimeout(resolve, 1));
  }
}

function playControls(page) {
  const snapshot = async () => {
    const pending = window.roadfolk.fullState();
    await page.next();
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
  return { snapshot, key, move, mouseEvent, click };
}

const cases = {
  // What the captures must not do, so that they can't pass by never saving anywhere.
  async play({ wasm }) {
    const slots = new Map([[AUTOSAVE, ORIGINAL.toString("base64")]]);
    const { seen, record } = watchSheet();
    const page = await openPage("?seed=7", { wasm, slots, record });
    for (let i = 0; i < 3; i++) await page.next();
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
      await page.next();
      page.leave();
      assert.equal(slots.get(AUTOSAVE), original);
      assert.equal(slots.get(manual), damaged);
    }
    slots.set(manual, original);
    const playing = await openPage("?continue", { wasm, slots });
    await playing.next();
    // A newer tab replaces the autosave while this game is running.
    slots.set(AUTOSAVE, future.toString("base64"));
    playing.leave();
    assert.equal(slots.get(AUTOSAVE), future.toString("base64"));
    assert.equal(slots.get(manual), original);
    slots.delete(AUTOSAVE);
    const resumed = await openPage("?continue", { wasm, slots });
    await resumed.next();
    resumed.leave();
    const upgraded = Buffer.from(slots.get(AUTOSAVE), "base64");
    assert.equal(upgraded.readUInt32LE(upgraded.indexOf(0) + 1 + "RFWORLD".length), 2);
    assert.equal(slots.get(manual), original);
    return "pagehide protects failed resumes, previews and newer autosaves, then saves a resumed v1 game as v2";
  },
  async deviceLoss({ wasm }) {
    const seed = "?backend=webgl2&seed=7&warmup=120&agent";
    const slots = new Map(), manual = "roadfolk/slot1.sav";
    const page = await openPage(seed, { wasm, slots });
    await page.next();
    for (const type of ["keydown", "keyup"])
      window.dispatchEvent(Object.assign(new Event(type), { code: "Equal", key: "=" }));
    const href = await page.lose();
    const saved = slots.get(AUTOSAVE);
    assert.match(Buffer.from(saved, "base64").toString("latin1"), /\nspeed=2\n/);
    assert.match(href, /^\?agent=&continue=&recover=[a-f0-9]{64}$/);

    // A competing manual save with a later timestamp wins ordinary
    // Continue. Loss recovery must load the actual game that just quit.
    const future = Buffer.from(ORIGINAL.toString("latin1").replace("saved=0", "saved=4102444800"), "latin1");
    slots.set(manual, future.toString("base64"));
    const resumed = await openPage(href, { wasm, slots });
    await resumed.next();
    const state = window.roadfolk.state();
    assert.equal(state.seed, "7");
    assert.equal(state.speed, 2);
    assert(state.tick >= 120 && state.tick < 240, "replayed the launch warmup");
    resumed.leave();
    const replaced = ORIGINAL.toString("base64");
    slots.set(AUTOSAVE, replaced);
    const stale = await openPage(href, { wasm, slots });
    await stale.next();
    assert.equal(window.roadfolk.state().panel, "load");
    stale.leave();
    assert.equal(slots.get(AUTOSAVE), replaced);

    // The slot changes after the host takes its snapshot but before
    // Blood reads it. The replacement must survive this page's exit.
    const raced = new Map(slots);
    let remaining = 1;
    raced.get = key => {
      if (key === AUTOSAVE && remaining-- > 0) return saved;
      return Map.prototype.get.call(raced, key);
    };
    const changing = await openPage(href, { wasm, slots: raced });
    await changing.next();
    assert.equal(window.roadfolk.state().panel, "load");
    changing.leave();
    assert.equal(raced.get(AUTOSAVE), replaced);

    // Change even later, between the menu's scan and automatic Load.
    // The replacement must still be selectable with Enter.
    raced.delete(manual);
    remaining = 2;
    const choose = await openPage(href, { wasm, slots: raced });
    await choose.next();
    assert.equal(window.roadfolk.state().panel, "load");
    for (const type of ["keydown", "keyup"])
      window.dispatchEvent(Object.assign(new Event(type), { code: "Enter", key: "Enter" }));
    const selected = window.roadfolk.fullState();
    await choose.next();
    const replacement = await selected;
    assert.equal(replacement.mode, "map");
    assert.equal(replacement.seed, "5");
    choose.leave();

    const blocked = await openPage(seed, { wasm, slots });
    await blocked.next();
    const damaged = ORIGINAL.subarray(0, -1).toString("base64");
    slots.set(AUTOSAVE, damaged);
    assert.equal(await blocked.lose(), "?agent=&menu=load");
    assert.match(blocked.status.textContent, /since the last save/);
    assert.equal(slots.get(AUTOSAVE), damaged);
    assert.equal(slots.get(manual), future.toString("base64"));
    return "a lost device keeps pending input, pins the quit save and never restarts over a changed or protected slot";
  },
  async sampling({ wasm }) {
    const { fieldSchedule } = await import("../tools/webgpu/sampling.js");
    const { counts } = await import("../tools/webgpu/measure.js");
    const { placements } = await import("../tools/webgpu/atlas.js");
    // Keep the model bank cold in both passes. CPU figures have a separate
    // atlas and are independent of the model upload schedule.
    const figures = workerData.figures ?? new Map();
    if (typeof wasm === "string") wasm = readFileSync(wasm);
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
      const page = await openPage("?demo&seed=7&warmup=12000&zoom=2.8", { wasm, slots: new Map(), observe, figures });
      await until(page, () => slots, 120, "map models did not finish");
      schedule.finish();
      if (reference) assert.deepEqual(slots, reference, "a different time slice moved the map sprites");
      reference = slots;
      page.leave();
    }
    return "staged map sprites keep their slots when the grain stages finish together or separately";
  },
  async catalogue({ wasm, search }) {
    let planned;
    const observe = { open(e, id) { planned = e.roadfolk_catalogue(id, 1); } };
    const page = await openPage(search, { wasm, slots: new Map(), observe });
    page.leave();
    assert.equal(planned, CATALOGUE.models);
    return `${search} queues ${planned} models before its first frame`;
  },
  async tofu({ wasm }) {
    const search = "?seed=7&demo=economy&warmup=3600&agent";
    const page = await openPage(search, { wasm, slots: new Map() });
    const pending = window.roadfolk.fullState();
    await page.next();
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
  async prospecting({ wasm }) {
    const slots = new Map();
    const page = await openPage("?seed=7&demo=prospecting&look-at=40,40&warmup=850&agent", { wasm, slots });
    const { snapshot, click } = playControls(page);
    const first = await snapshot();
    assert.equal(first.prospectors.length, 0);
    assert.deepEqual(new Set(first.signs.map(s => s.grade)), new Set([1, 2, 3]));
    assert.deepEqual(new Set(first.signs.map(s => s.mineral)), new Set(["Gold", "Iron", "Coal", "Granite"]));
    const flag = first.roads.paths[0].ends[1];
    click(window.roadfolk.screen(...flag));
    const open = await snapshot();
    assert.equal(open.panel, "survey");
    assert(open.prospectTarget && !open.postDigTarget);
    click(open.prospectTarget);
    const sent = await snapshot();
    assert.equal(sent.prospectors.length, 1);
    assert.deepEqual(sent.prospectors[0].flag, flag);
    assert.equal(sent.prospectors[0].phase, "road");
    assert(!sent.prospectTarget);
    page.leave();
    assert(slots.has(AUTOSAVE));
    const resumed = await openPage("?continue&agent", { wasm, slots });
    const loaded = await playControls(resumed).snapshot();
    assert.deepEqual(loaded.signs, first.signs);
    assert.equal(loaded.prospectors.length, 1);
    assert.deepEqual(loaded.prospectors[0].flag, flag);
    assert(loaded.tick >= sent.tick);
    resumed.leave();
    return "a flag dispatch and completed survey signs survive page exit and Continue";
  },
  async demolition({ wasm }) {
    const search = "?seed=7&agent";
    const page = await openPage(search, { wasm, slots: new Map() });
    const { snapshot, key, move, mouseEvent, click } = playControls(page);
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
    for (let i = 0; i < 3; i++) await page.next();
    page.leave();
    check();
    return search + " leaves the browser's saves alone";
  },
  async draft({ wasm }) {
    const search = "?seed=7&walk&agent";
    const page = await openPage(search, { wasm, slots: new Map() });
    const snapshot = async () => {
      const pending = window.roadfolk.fullState();
      await page.next();
      return await pending;
    };
    const key = (code, label) => {
      window.dispatchEvent(Object.assign(new Event("keydown", { cancelable: true }), { code, key: label, repeat: false }));
      window.dispatchEvent(Object.assign(new Event("keyup", { cancelable: true }), { code, key: label }));
    };
    const mouse = (target, type, { x, y }) => target.dispatchEvent(
      Object.assign(new Event(type, { cancelable: true }), { button: 0, clientX: x, clientY: y }));
    const click = point => {
      mouse(window, "mousemove", point);
      mouse(page.canvas, "mousedown", point);
      mouse(window, "mouseup", point);
    };
    const plan = async () => {
      key("KeyB", "b");
      click((await snapshot()).buildTargets.Woodcutter);
      key("KeyP", "p");
      const state = await snapshot();
      assert.equal(state.tool, "draft");
      assert.deepEqual(state.draft, { kind: "Woodcutter", site: null, problem: "no site" });
    };
    let state = await snapshot();
    for (let i = 0; state.mode !== "walk" && i < 2000; i++) state = await snapshot();
    assert.equal(state.mode, "walk");
    await plan();
    const [col, row] = state.player.tile;
    let site;
    for (let i = 0; !site && i < 169; i++) {
      const tile = [col - 6 + i % 13, row - 6 + Math.floor(i / 13)];
      const at = window.roadfolk.screen(...tile);
      if (!at) continue;
      mouse(window, "mousemove", at);
      state = await snapshot();
      if (state.hoverLegal && String(state.hover) === String(tile)) site = tile;
    }
    assert(site, "a site for the plan is on screen");
    click(window.roadfolk.screen(...site));
    state = await snapshot();
    assert.deepEqual(state.draft, { kind: "Woodcutter", site, problem: "" });
    // Both reach the game in one frame, and discarding wins.
    key("Enter", "Enter");
    key("Escape", "Escape");
    state = await snapshot();
    assert.equal(state.tool, "inspect");
    assert.equal(state.buildings.length, 1);
    assert.equal(state.roads.flags, 1);
    await plan();
    click(window.roadfolk.screen(...site));
    await snapshot();
    key("Enter", "Enter");
    await snapshot();
    state = await snapshot();
    assert.equal(state.tool, "inspect");
    assert.equal(state.buildings.length, 2);
    assert.deepEqual(state.buildings[1].tile, site);
    assert.notEqual(state.buildings[1].connected, false);
    page.leave();
    return search + " plans a building with its road, discards it, then builds it connected";
  },
  async walkCapture({ wasm }) {
    const search = "?seed=7&walk&agent&look-at=56,44&circle=0,4.5&look-up=27&dig-stage=3,4&screenshot=x";
    const { slots, check } = lockedSlots(search);
    let walkDrawn = false;
    const record = (call, name) => {
      if (call === "uniform" && name === "Strength") walkDrawn = true;
    };
    const page = await openPage(search, { wasm, slots, record });
    await page.next();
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
      await page.next();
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
    const record = (call, name, value) => {
      if (call === "uniform" && name === "Strength") strength = value;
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
  const cold = workerData.figures?.size === 0;
  const message = await cases[workerData.name](workerData);
  parentPort.postMessage({ message, figures: cold ? workerData.figures : undefined });
} else {
  const { gameIds, runGameTests, selectCases } = await import("./test_cases.mjs");
  await runGameTests(selectCases(gameIds));
}
