// tools/sample.mjs: CSV rows from snapshots and the best-stretch report.
import assert from "node:assert/strict";
import { test } from "node:test";
import { header, parse, report, row } from "./sample.mjs";

const bakery = (tile, status, extra = {}) => ({ kind: "Bakery", tile, status, inputs: { Flour: 2, Water: 1 }, ...extra });
const state = (tick, statuses, bread, extra = {}) => ({ tick, mode: "walk", paused: false, speed: 16, produced: { Bread: bread },
  buildings: [{ kind: "Headquarters", tile: [32, 32] }, bakery([9, 9], "working", { connected: false }),
    ...statuses.map((s, i) => bakery([28 + i, 34], s))], ...extra });

const csv = states => {
  const q = v => { const s = v === undefined || v === null ? "" : typeof v === "object" ? JSON.stringify(v) : String(v); return /[",]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s; };
  return [header(2, "Bread").join(","), ...states.map(s => row(s, "Bakery", 2, "Bread").map(q).join(","))].join("\n");
};

test("row skips unconnected buildings and keeps inputs as one quoted cell", () => {
  const rows = parse(csv([state(100, ["working", "idle"], 7)]));
  assert.equal(rows[0].b1_tile, "28:34");
  assert.equal(rows[0].b2_status, "idle");
  assert.deepEqual(JSON.parse(rows[0].b1_inputs), { Flour: 2, Water: 1 });
  assert.equal(rows[0].produced_Bread, "7");
});

test("report: strict needs both working in walk samples; unpaused lets idle through", () => {
  const states = [
    state(0, ["paused", "working"], 0),
    state(1000, ["working", "working"], 10),
    state(2000, ["working", "idle"], 30),
    state(3000, ["working", "working"], 50, { mode: "map" }),
    state(4000, ["working", "working"], 70),
    state(9000, ["working", "working"], 170),
    state(11000, ["working", "paused"], 200),
  ];
  const r = report(parse(csv(states)));
  assert.deepEqual(r.strict, { from: 4000, to: 9000, span: 5000, rise: 100, pass: false });
  assert.deepEqual(r.unpaused, { from: 1000, to: 9000, span: 8000, rise: 160, pass: true });
  assert.deepEqual(r.modes, { walk: 6, map: 1 });
});
