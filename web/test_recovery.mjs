// Drive the host with test_abi's polling Wasm probe. Only the device and
// the browser are simulated. No WebGPU implementation is needed in CI.
import assert from "node:assert/strict";
import { launch, recoveryLink } from "./host.js";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { mockPlatform } from "./mock_gpu.mjs";
import { savedGames } from "./saves.js";

const seeded = "?backend=webgpu&demo&seed=7&warmup=12000&zoom=2.8&walk&kinds=Well&kinds=Mill";
for (const agent of ["", "&agent"]) {
  const search = seeded + agent;
  const retry = new URLSearchParams(recoveryLink(search, "retry").href);
  assert.deepEqual([...retry], [...new URLSearchParams(search.replace("backend=webgpu&", ""))]);
  const menu = agent ? "?agent=&" : "?";
  assert.equal(recoveryLink(search, "saved", "abc").href, menu + "continue=&recover=abc");
  assert.equal(recoveryLink(search, "failed").href, menu + "menu=main");
  assert.match(recoveryLink(search, "failed").warning, /Autosave failed/);
  assert.equal(recoveryLink(search, "interrupted").href, menu + "menu=load");
  assert.equal(recoveryLink(search, "saved").href, menu + "menu=load");
}

const original = readFileSync(new URL("../fixtures/saves/dig-economy-0c73355.sav", import.meta.url));
const slots = new Map([
  ["roadfolk/autosave.sav", original.toString("base64")],
  ["roadfolk/slot1.sav", "invalid base64!"],
  ["roadfolk/slot2.sav", ""],
  ["roadfolk/slot7.sav", "AP8q"], // Preserve even a header we don't understand.
  ["roadfolk/slot8.sav", Buffer.from("RFSAVE1\nname=<img>\n\0").toString("base64")],
  ["roadfolk/slot9.sav", "ABCD"], ["roadfolk/options.txt", "ABCD"], ["other", "ABCD"],
]);
const exports = savedGames({ getItem: key => slots.get(key) ?? null });
assert.deepEqual(exports.map(row => row.file), ["autosave.sav", "slot1.sav", "slot2.sav", "slot7.sav", "slot8.sav"]);
assert.deepEqual(Buffer.from(exports[0].bytes), original);
assert.equal(exports[0].label, "Dig economy");
assert.equal(exports[1].bytes, undefined);
assert.equal(exports[2].bytes, undefined);
assert.deepEqual([...exports[3].bytes], [0, 255, 42]);
assert.equal(exports[4].label, "<img>");
assert.deepEqual(savedGames({ getItem: () => null }), []);
assert.throws(() => savedGames({ getItem() { throw Error("blocked"); } }), /blocked/);

export async function testRecovery(binary) {
  const instantiate = WebAssembly.instantiate, log = console.error;
  const { window, fetch, requestAnimationFrame, cancelAnimationFrame } = globalThis;
  try {
    console.error = () => {}; // These failures are deliberate.
    for (const fault of ["missing", "stale", "trap", "quit-trap", "capture", "saved", "quota", "dropped"]) {
      const search = fault === "capture" ? seeded + "&screenshot=x" : seeded;
      const trap = ["trap", "quit-trap", "capture"].includes(fault);
      const win = new EventTarget(), canvas = new EventTarget();
      const slots = new Map(), pending = Promise.withResolvers();
      if (fault === "capture") slots.set("roadfolk/autosave.sav", "b2xk");
      let lose, frame, link, closed = 0, trapped = false, callsAfterTrap = 0;
      const status = {
        ownerDocument: { createElement: () => link = {} },
        append(...items) { this.textContent += items.join(""); },
      };
      win.localStorage = { getItem: key => slots.get(key) ?? null, setItem(key, value) {
        if (fault === "dropped" && slots.has(key)) return;
        if (fault === "quota" && slots.has(key)) throw Error("Storage full");
        slots.set(key, value);
      } };
      Object.assign(canvas, {
        ownerDocument: { defaultView: win }, clientWidth: 8, clientHeight: 8, focus() {},
      });
      Object.assign(globalThis, {
        window: win, requestAnimationFrame: fn => { frame = fn; }, cancelAnimationFrame: () => { frame = null; },
        fetch: async url => new URL(url).pathname.endsWith(".wasm") ? new Response(binary) :
          new Response("asset", { status: fault === "missing" ? 404 : 200 }),
      });
      async function prepare(canvas, mem, failed) {
        lose = () => failed(Error("device lost"));
        if (fault === "missing") await pending.promise;
        return mockPlatform(canvas, mem, failed, name => { if (name === "destroy") closed++; });
      }
      WebAssembly.instantiate = async (module, imports) => {
        const { exports } = await instantiate(module, imports);
        const ptr = exports.__blood_last_trap_ptr();
        const key = exports.blood_alloc(64, 16);
        const data = new TextEncoder().encode("autosave.sav");
        new Uint8Array(exports.memory.buffer, key, data.length).set(data);
        let first = true;
        const wrapped = { ...exports,
          roadfolk_open(id, width, height, dpi, p, n, recover) {
            const result = exports.roadfolk_open(id, width, height, dpi, p, n, recover);
            return result && fault === "capture" ? 2 : result;
          },
          roadfolk_frame(id, now) {
            if (!first && trap) {
              exports.memory.grow(1);
              new DataView(exports.memory.buffer).setUint32(ptr, 7, true);
              trapped = true;
              throw new WebAssembly.RuntimeError("unreachable");
            }
            // The periodic save is older than the quit. Only the latter
            // can authorise Continue, even when it writes no slot at all.
            if (fault !== "capture" && (first || fault !== "stale"))
              imports.env.rf_web_storage_write(key, data.length, key, first ? 1 : 2);
            if (!first) return 0;
            first = false;
            return exports.roadfolk_frame(id, now);
          },
        };
        for (const [name, value] of Object.entries(wrapped)) {
          if (typeof value !== "function") continue;
          wrapped[name] = new Proxy(value, { apply(fn, _, args) {
            if (trapped) callsAfterTrap++;
            return fn(...args);
          } });
        }
        return { exports: wrapped };
      };
      let refresh;
      await launch(canvas, status, search, { interrupted(href) { refresh = href; } }, prepare);
      if (fault === "missing") {
        assert.equal(refresh, undefined);
        assert.match(status.textContent, /HTTP 404/);
        assert.equal(closed, 0);
        pending.resolve();
        await new Promise(resolve => setImmediate(resolve));
        assert.equal(frame, null);
        assert.equal(link.href, recoveryLink(seeded, "retry").href);
      } else {
        assert.ok(status.hidden, status.textContent);
        frame();
        const before = slots.get("roadfolk/autosave.sav");
        assert.ok(before);
        if (trap && fault !== "quit-trap") frame();
        const losing = lose();
        // Even a build completing while the digest is pending must
        // see the safe refresh target before any further navigation.
        assert.equal(refresh, fault === "capture" ? undefined :
          ["quota", "dropped", "quit-trap"].includes(fault) ? "?menu=main" : "?menu=load");
        await losing;
        win.dispatchEvent(new Event("pagehide"));
        assert.equal(frame, null);
        assert.equal(status.hidden, false);
        assert.equal(callsAfterTrap, 0);
        if (trap) assert.match(status.textContent, /Blood trap 7/);
        const outcome = {
          stale: "interrupted", dropped: "failed", trap: "interrupted", "quit-trap": "failed", capture: "retry", saved: "saved", quota: "failed",
        }[fault];
        if (outcome === "failed") assert.match(status.textContent, /Autosave failed/);
        const hash = createHash("sha256").update(slots.get("roadfolk/autosave.sav")).digest("hex");
        assert.equal(link.href, recoveryLink(search, outcome, hash).href);
        assert.equal(slots.get("roadfolk/autosave.sav") !== before, fault === "saved");
      }
      assert.equal(closed, 1);
    }
  } finally {
    WebAssembly.instantiate = instantiate;
    console.error = log;
    Object.assign(globalThis, { window, fetch, requestAnimationFrame, cancelAnimationFrame });
  }
  console.log("PASS standalone save export, recovery URLs, stale and missing writes, quota, terminal trap and late renderer cleanup");
}
