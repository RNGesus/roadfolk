// Exercise the real read-ahead and publication code, controlling IDB completion.
import assert from "node:assert/strict";
import { bakeCache, bakeVersions } from "./bakes.js";

const wasm = Uint8Array.of(1), files = [["assets/tune.txt", Uint8Array.of(2)]];
const inputs = [wasm, files, "gpu", "renderer"];
const { models: version, figures } = await bakeVersions(...inputs);
for (const [i, change] of [Uint8Array.of(3), [[files[0][0], Uint8Array.of(4)]], "gpu2", "renderer2"].entries()) {
  const other = await bakeVersions(...inputs.with(i, change));
  assert.notEqual(other.models, version);
  assert.equal(other.figures === figures, i >= 2);
}

const model = n => `bakes/models/${n}.bin`;
const figure = n => `bakes/figures/${n}.bin`;
const rows = new Map(), pending = [], writes = [];
let open, closed = 0, rejectRead = false, rejectCleanup = false;
const db = {
  close() { closed++; },
  transaction(name, mode) {
    assert.equal(name, "sprites");
    const tx = {
      objectStore: () => ({
        index(name) { assert.equal(name, "build"); return this; },
        getAll([[build, from], [, to]], count) {
          assert.equal(build, from >= 96 && from < 736 ? figures : version);
          const req = {};
          pending.push(() => {
            if (rejectRead) return req.onerror();
            req.result = [...rows.values()].filter(r => from <= r.id && r.id < to).slice(0, count);
            req.onsuccess();
          });
          return req;
        },
        delete([from, to, lowerOpen, upperOpen]) {
          assert.equal(mode, "readwrite");
          assert.deepEqual([from, to, lowerOpen, upperOpen], [0, 96, false, true]);
          if (rejectCleanup) throw Error("Permission denied");
          for (const id of rows.keys()) if (id >= from && id < to) rows.delete(id);
        },
        put(record) { writes.push({ record, tx }); },
      }),
    };
    return tx;
  },
};
const controller = new AbortController();
const cache = bakeCache(controller.signal);
assert.equal(cache.enabled("bakes/models"), false);
Object.defineProperty(globalThis, "indexedDB", { configurable: true, get() { throw new Error("denied"); } });
await bakeCache(controller.signal).start(...inputs);
Object.defineProperty(globalThis, "indexedDB", { configurable: true, value: {
  open(name) { assert.equal(name, "roadfolk-bakes"); return open = { result: db }; },
} });
globalThis.IDBKeyRange = { bound: (...args) => args };
const payload = new Uint8Array(32).fill(127);
for (const id of [-1, 0, 1, 95, 735, 831, 832]) rows.set(id, { id, version: "older", data: payload });
await cache.start(...inputs);
assert.equal(cache.enabled("bakes/models"), false);
open.onsuccess();
assert.deepEqual([...rows.keys()], [-1, 735, 831, 832]);
assert.ok(cache.enabled("bakes/models") && cache.enabled("bakes/figures"));
assert.equal(cache.enabled("this browser's storage"), false);
assert.equal(cache.enabled(model(0)), false);
assert.equal(cache.read(model(0)), undefined); // Prefetch late.
cache.write("slot1.sav", payload);
cache.write(model(96), payload);
cache.write(figure(640), payload);
cache.write(figure(0), new Uint8Array(100 * 1024));
assert.equal(writes.length, 0);
for (const path of [model(0), model(1), figure(0)]) {
  cache.write(path, payload);
  await Promise.resolve();
  const { record, tx } = writes.shift();
  rows.set(record.id, record);
  tx.oncomplete();
}
payload.fill(0); // Borrowed Wasm memory is already gone.
rows.set(738, { ...rows.get(737), id: 738, version: "old" });
rows.set(739, { id: 739, version, data: "bad" });
rows.set(740, { id: 740, version, data: Uint8Array.of(1) });
rows.set(97, { id: 97, version: figures, data: new Uint8Array(100 * 1024) });
async function deliver() {
  while (pending.length) pending.shift()();
  await new Promise(resolve => setImmediate(resolve));
}
await deliver();
assert.equal(cache.enabled(model(0)), true); // Skip a late persistence snapshot.
assert.equal(cache.enabled(model(1)), true); // Available during a running bake.
assert.equal(cache.enabled(model(2)), false); // Obsolete version.
assert.equal(cache.read(model(0)), undefined);
cache.write(model(0), payload); // Matching late record, not another write.
assert.equal(writes.length, 0);
assert.deepEqual(cache.read(model(1)), new Uint8Array(32).fill(127));
assert.equal(cache.enabled(model(1)), false); // Blood may need to repair it.
for (const i of [1, 2, 3, 4, 5]) assert.equal(cache.read(model(i)), undefined);
assert.equal(cache.read(figure(0))[0], 127);
assert.equal(cache.read(figure(1)), undefined);
cache.write(figure(1), payload);
cache.write(model(1), payload); // Record returned but rejected: must repair.
const [{ tx }, second] = writes.splice(0);
assert.equal(second.tx, tx);
tx.onabort(); // Quota failure disables further writes, not reads.
assert.equal(cache.enabled("bakes/writable"), false);
cache.write(figure(2), payload);
assert.equal(writes.length, 0);
controller.abort();
await deliver();
assert.equal(closed, 1);
assert.equal(cache.enabled("bakes/figures"), false);
const again = bakeCache(new AbortController().signal);
await again.start(...inputs);
open.onsuccess();
await deliver();
assert.equal(again.read(model(0))[0], 127);
db.onversionchange();
assert.equal(again.enabled("bakes/models"), false);
// An older tab can recreate a retired key. A failed cleanup must not
// interfere with reads or writes to figures and existing WebGPU models.
rows.set(95, { id: 95, version, data: payload });
rejectCleanup = true;
const warm = bakeCache(new AbortController().signal);
await warm.start(...inputs);
open.onsuccess();
await deliver();
assert.equal(warm.read(model(0))[0], 127);
assert.equal(warm.read(figure(0))[0], 127);
warm.write(model(0), payload);
const gpuWrite = writes.shift();
assert.equal(gpuWrite.record.id, 736);
rows.set(gpuWrite.record.id, gpuWrite.record);
gpuWrite.tx.oncomplete();
db.onversionchange();
rejectCleanup = false;
const retry = bakeCache(new AbortController().signal);
await retry.start(...inputs);
open.onsuccess();
await deliver();
assert.equal(rows.has(95), false);
assert.equal(retry.read(model(0))[0], 0);
assert.equal(retry.read(figure(0))[0], 127);
assert(rows.has(735) && rows.has(831) && rows.has(832));
db.onversionchange();

// A slow store must not pin the whole catalogue. The first four model
// records fill the ready window; another incoming figure cannot grow it.
rows.clear();
const large = new Uint8Array(8 * 1024 * 1024);
for (let id = 736; id < 740; id++) rows.set(id, { id, version, data: large });
rows.set(96, { id: 96, version: figures, data: payload });
const full = bakeCache(new AbortController().signal);
await full.start(...inputs);
open.onsuccess();
await deliver();
assert.equal(full.read(figure(0)), undefined);
assert.equal(full.read(model(0)).length, large.length);
for (let i = 4; i < 11; i++) full.write(model(i), large);
assert.equal(writes.length, 6);
writes[0].tx.oncomplete();
writes.length = 0;
db.onversionchange();

const failed = bakeCache(new AbortController().signal);
await failed.start(...inputs);
rejectRead = true;
open.onsuccess();
await deliver();
assert.equal(failed.enabled("bakes/models"), false);
delete globalThis.indexedDB;
delete globalThis.IDBKeyRange;
console.log("PASS browser bake cache version, misses, bounds, late reads, quota and reopen");
