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

// --track player: rows from walk snapshots, the sidecar and the explorer report.
import { landmarks, sidecar, TRACK_HEADER, trackReport, trackRow } from "./sample.mjs";

const marks = {
  seed: "20",
  regions: [{ id: 0, kind: "Seat", name: "The Fenka Heartland", anchor: [32, 32], near: [33, 34] },
    { id: 1, kind: "Lakeshore", name: "Belmara's \"Lake\", north", anchor: [22, 33] }, { id: 2, kind: "Meadow", name: "Plains of Torja", anchor: [28, 42] }],
  ruins: [{ kind: "StoneRing", title: "the Stones of Torja", tile: [30, 46], radius: 2, region: 2, view: { stand: [31, 42], pitch: 0.12 } },
    { kind: "HarbourLight", title: "the Beacon of Belmara", tile: [25, 11], radius: 1, region: 1, view: null }],
};
const walker = (tick, tile, extra = {}, top = {}) => ({ ...marks, tick, mode: "walk", paused: false, speed: 1, ...top,
  player: { x: 0, y: 0, heading: 1, pitch: -0.15, tile, facing: null, region: 0, notice: null, facingRuin: null, walking: false, ...extra } });
const trackCsv = samples => [TRACK_HEADER.join(","), ...samples.map(([ms, s]) => trackRow(s, ms).map(v => {
  const t = v === undefined || v === null ? "" : String(v);
  return /[",]/.test(t) ? `"${t.replaceAll('"', '""')}"` : t;
}).join(","))].join("\n");

test("trackRow marks the ruin reached from the tile, and the sidecar keeps names but no views", () => {
  const [r] = parse(trackCsv([[1000.4, walker(40, [31, 44], { region: 2, notice: 2, facing: [30, 46], facingRuin: 0, walking: true })]]));
  assert.deepEqual({ ...r }, { ms: "1000", tick: "40", mode: "walk", paused: "false", speed: "1", tile: "31:44", region: "2", notice: "2",
    facing: "30:46", facing_ruin: "0", near_ruin: "0", walking: "true", heading: "1.000" });
  // Four steps from the ring's centre (radius 2) is reached, five is not.
  assert.equal(parse(trackCsv([[0, walker(1, [31, 42])]]))[0].near_ruin, "0");
  assert.equal(parse(trackCsv([[0, walker(1, [32, 41])]]))[0].near_ruin, "");
  const side = landmarks(walker(1, [0, 0]));
  assert.deepEqual(side.ruins[0], { kind: "StoneRing", title: "the Stones of Torja", tile: [30, 46], radius: 2, region: 2 });
  assert.deepEqual(side.regions[1], { id: 1, kind: "Lakeshore", name: "Belmara's \"Lake\", north" });
  assert.equal(sidecar("target/steer/explore.csv"), "target/steer/explore.landmarks.json");
});

test("track report: regions in order of entry, ruins reached and looked at, the longest stall", () => {
  const samples = [
    [0, walker(0, [33, 34], { walking: true })],
    [1000, walker(20, [33, 36], { walking: true })],
    [2000, walker(40, [32, 39], { region: 2, notice: 2, walking: true })],
    // Pressing into something on 32,40 for 4 s (the tile never changes), then free again.
    [3000, walker(60, [32, 40], { region: 2, walking: true })],
    [4000, walker(80, [32, 40], { region: 2 })],
    [5000, walker(100, [32, 40], { region: 2, walking: true })],
    [7000, walker(140, [32, 40], { region: 2, walking: true })],
    [8000, walker(160, [31, 42], { region: 2, walking: true })],
    // Looking at the ring from its view, keys up: not a stall however long.
    [9000, walker(180, [31, 42], { region: 2, facing: [30, 46], facingRuin: 0 })],
    [20000, walker(400, [31, 42], { region: 2, facing: [30, 46], facingRuin: 0 })],
    [21000, walker(420, [31, 42], { region: 1 }, { mode: "map" })],
  ];
  const r = trackReport(parse(trackCsv(samples)), marks);
  assert.deepEqual(r.regions.entered, [{ id: 0, name: "The Fenka Heartland", tick: 0, ms: 0 }, { id: 2, name: "Plains of Torja", tick: 40, ms: 2000 }]);
  assert.deepEqual(r.regions.missing, [{ id: 1, name: "Belmara's \"Lake\", north" }], "a map sample doesn't count");
  assert.deepEqual(r.ruins.list[0], { index: 0, title: "the Stones of Torja", reached: { tick: 160, ms: 8000 }, lookedAt: { tick: 180, ms: 9000 } });
  assert.deepEqual(r.ruins.list[1], { index: 1, title: "the Beacon of Belmara", reached: null, lookedAt: null });
  assert.deepEqual([r.ruins.total, r.ruins.reached, r.ruins.lookedAt], [2, 1, 1]);
  assert.deepEqual(r.stalls.longest, { tile: [32, 40], from: { tick: 60, ms: 3000 }, to: { tick: 140, ms: 7000 }, seconds: 4 });
  assert.equal(r.stalls.count, 1);
  assert.equal(r.pass, false);
  assert.deepEqual(r.modes, { walk: 10, map: 1 });

  // Into the lake region and at the beacon: everything visited, so it passes.
  const done = trackReport(parse(trackCsv([...samples, [22000, walker(440, [27, 11], { region: 1, facing: [25, 11], facingRuin: 1 })]])), marks, 5);
  assert.equal(done.pass, true);
  assert.equal(done.stalls.longest, null, "4 s is under --stall 5");
  // Without the sidecar the totals come from what the rows saw.
  assert.equal(trackReport(parse(trackCsv(samples))).regions.total, 3);
});

test("track row keeps the schema and records sailing snapshots", () => {
  const [r] = parse(trackCsv([[1000.4, walker(40, [27, 11], { region: 1, notice: 1, facing: [25, 11], facingRuin: 1 }, { mode: "sail" })]]));
  assert.deepEqual(Object.keys(r), TRACK_HEADER);
  assert.equal(r.mode, "sail");
  assert.equal(r.walking, "false");
  assert.equal(r.tile, "27:11");
  assert.equal(r.near_ruin, "1");
});

test("track report: sailing gives no credit and fails an otherwise complete walking trial", () => {
  const aboard = [2000, walker(20, [27, 11], { region: 1, facing: [25, 11], facingRuin: 1 }, { mode: "sail" })];
  const mixed = [
    [0, walker(0, [33, 34], { walking: true })],
    [1000, walker(10, [32, 40], { region: 2, walking: true })],
    aboard,
    [3000, walker(30, [32, 40], { region: 2, walking: true })],
    [5000, walker(50, [32, 40], { region: 2, walking: true })],
    // All regions and ruins are reached and looked at on foot.
    [6000, walker(60, [30, 46], { region: 2, facing: [30, 46], facingRuin: 0, walking: true })],
    [7000, walker(70, [27, 11], { region: 1, facing: [25, 11], facingRuin: 1, walking: true })],
  ];
  const rows = parse(trackCsv(mixed));
  const beforeFoot = trackReport(rows.slice(0, 5), marks);
  assert.deepEqual(beforeFoot.modes, { walk: 4, sail: 1 });
  assert.deepEqual(beforeFoot.regions.missing, [{ id: 1, name: "Belmara's \"Lake\", north" }], "sail region doesn't count");
  assert.equal(beforeFoot.ruins.list[1].reached, null, "sail tile doesn't reach a ruin");
  assert.equal(beforeFoot.ruins.list[1].lookedAt, null, "sail facing doesn't look at a ruin");
  assert.equal(beforeFoot.stalls.count, 0, "sail sample breaks the held-key run on 32,40");

  const r = trackReport(rows, marks);
  assert.deepEqual(r.modes, { walk: 6, sail: 1 });
  assert.equal(r.regions.missing.length, 0);
  assert.ok(r.ruins.list.every(ruin => ruin.reached && ruin.lookedAt));
  assert.equal(r.pass, false, "any sail sample fails the walking-only trial");
});
