import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { browserBridge } from "../web/bridge.js";
import { memoryAccess } from "../web/rf_webgl2.js";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { gameState, select } from "./game-state.mjs";
import { coordinates, findPath, hexDistance, straightRun, visit, walkTo } from "./walk-to.mjs";
import { place, placeArgs } from "./place.mjs";
import { askJev } from "./jev.mjs";

const state = { tick: 0, player: { x: 1 }, buildings: [{ progress: 0 }], hover: null };
const session = "scout";

test("select handles objects, array indices, null and zero but not missing or inherited properties", () => {
  assert.equal(select(state), state);
  assert.equal(select(state, "player.x"), 1);
  assert.equal(select(state, "buildings.0.progress"), 0);
  assert.equal(select(state, "hover"), null);
  for (const path of ["buildings.1", "player.constructor", "hover.x"]) {
    assert.throws(() => select(state, path), /Unknown state path/);
  }
});

test("wait tolerates startup, polls full snapshots and filters only the match", async () => {
  const replies = [null, state, { ...state, tick: 20 }];
  const tick = await gameState({ session, path: "tick", wait: "state.tick >= 20" }, (name) => {
    assert.equal(name, session);
    return replies.shift();
  });
  assert.equal(tick, 20);
  assert.equal(replies.length, 0);
});

test("wait times out and bad predicates do not silently succeed", async () => {
  const run = () => state;
  await assert.rejects(gameState({ session, wait: "state.tick > 20", timeout: 15 }, run), /Timed out/);
  assert.equal(await gameState({ session, wait: "s => s.tick === 0" }, run), state);
  await assert.rejects(gameState({ session, wait: "state.player" }, run), /boolean expression/);
  await assert.rejects(gameState({ session }, () => null), /No state/);
});

test("--screen uses the sampled terrain positions, view scale and CSS viewport, not backing pixels", async () => {
  const buffer = new ArrayBuffer(1024);
  const window = { innerWidth: 640, innerHeight: 480, addEventListener() {} };
  const canvas = {
    ownerDocument: { defaultView: window }, width: 1280, height: 960,
    getBoundingClientRect: () => ({ left: 10, top: 20, right: 650, bottom: 500, width: 640, height: 480 }),
  };
  const page = { window };
  const env = browserBridge(canvas, memoryAccess(() => ({ buffer })), true, new AbortController().signal);
  const run = (name, timeout, expression = "window.roadfolk.state()") => {
    assert.equal(name, session);
    return JSON.parse(JSON.stringify(runInNewContext(expression, page)));
  };
  const point = screen => gameState({ session, screen }, run);
  const publish = (mode, ox, oy, scale, extra = {}) => {
    const bytes = new TextEncoder().encode(JSON.stringify({ mode, ...extra }));
    new Uint8Array(buffer).set(bytes);
    new Float32Array(buffer, 512).set(mode === "walk"
      ? [NaN, NaN, 32, 0, 16.4, 17.8, 645, 14]
      : [0, 0, 32, 0, 16, 17, 48, 14]);
    env.rf_web_snapshot(0, bytes.length, 512, 2, 2, ox * 2, oy * 2, scale * 2);
    new Uint8Array(buffer).fill(0);
  };
  await assert.rejects(point("1,1"), /No state/);
  publish("map", -20, 50, 1.5);
  assert.deepEqual(await point("1,1"), { x: 62, y: 91 });
  assert.equal(await point("0,0"), null);
  assert.equal(await point("2,0"), null);
  publish("map", 500, 300, 3);
  assert.deepEqual(await point("0,1"), { x: 558, y: 371 });
  assert.equal(await point("1,1"), null);
  publish("walk", 0, 0, 1, {
    walkGrid: [[2, 0], [16, 0]], buildTargets: { Farm: { x: 160, y: 224 } },
    priorityTargets: { High: { x: 160, y: 224 } },
    keepAll: ["Bread"], keepAllTargets: { Bread: { x: 51.6, y: 60 }, Fish: { x: 1270, y: 30 } },
    stockTargets: { Bread: null, Fish: 16 }, stockDownTargets: { Fish: { x: 40, y: 80 } },
    stockUpTargets: { Fish: { x: 80, y: 80 }, TofuBlock: { x: 1400, y: 30 } },
  });
  assert.deepEqual(await gameState({ session, path: "priorityTargets.High" }, run), { x: 90, y: 132 });
  assert.deepEqual(await gameState({ session, path: "buildTargets.Farm" }, run), { x: 90, y: 132 });
  assert.equal(Object.hasOwn(run(session), "walkGrid"), false);
  runInNewContext("window.roadfolk.walkGrid()[0][0] = 0", page);
  assert.deepEqual(run(session, 100, "window.roadfolk.walkGrid()"), [[2, 0], [16, 0]]);
  assert.deepEqual(await gameState({ session, path: "keepAllTargets" }, run), { Bread: { x: 36, y: 50 } });
  assert.deepEqual(await gameState({ session, path: "keepAllTargets.Bread" }, run), { x: 36, y: 50 });
  assert.deepEqual(await gameState({ session, path: "keepAll" }, run), ["Bread"]);
  assert.deepEqual(await gameState({ session, path: "stockTargets" }, run), { Bread: null, Fish: 16 });
  assert.deepEqual(await gameState({ session, path: "stockDownTargets" }, run), { Fish: { x: 30, y: 60 } });
  assert.deepEqual(await gameState({ session, path: "stockUpTargets" }, run), { Fish: { x: 50, y: 60 } });
  assert.deepEqual(await point("0,1"), { x: 26, y: 38 });
  assert.equal(await point("0,0"), null); // clipped by the walk camera
  assert.equal(await point("1,1"), null); // outside the CSS viewport
  publish("menu", 0, 0, 1);
  assert.equal(run(session, 100, "window.roadfolk.walkGrid()"), null);
  assert.equal(await point("0,1"), null);
  await assert.rejects(point("1,2);alert(1)"), /COL,ROW/);
  await assert.rejects(gameState({ session, path: "tool", screen: "1,2" }, run), /without a path/);

  // The focus reaches the game as numbers only: near, then targets.
  const focus = () => {
    const len = env.rf_web_agent_focus(64, 16);
    return len < 0 ? null : [...new Int32Array(buffer, 64, len)];
  };
  assert.equal(focus(), null);
  assert.deepEqual(run(session, 100, "window.roadfolk.focus({ near: [32, 29], to: [[32, 33], [31, 28]] })"),
    { near: [32, 29], to: [[32, 33], [31, 28]] });
  assert.deepEqual(focus(), [32, 29, 32, 33, 31, 28]);
  for (const bad of ["{ near: [1.5, 2] }", "{ near: [1, 2], to: [[1]] }", "{ near: [-1, 2] }", "'1,2'",
    "{ near: [1, 2], to: Array.from({ length: 32 }, () => [1, 1]) }"]) {
    assert.throws(() => runInNewContext(`window.roadfolk.focus(${bad})`, page), /focus expects/);
  }
  assert.deepEqual(focus(), [32, 29, 32, 33, 31, 28], "a rejected focus keeps the last one");
  runInNewContext("window.roadfolk.focus(null)", page);
  assert.equal(focus(), null);
});

// A fresh observation is mandatory between presses. Advance a fake clock so stalls
// and timeouts are deterministic; replay imperfect turns instead of assuming exact FPS.
function fakeWalk(...poses) {
  const presses = [];
  let ms = 0, sampled = false;
  return {
    presses,
    now: () => ms,
    read() {
      sampled = true;
      const pose = poses.length > 1 ? poses.shift() : poses[0];
      return { mode: "walk", paused: true, grid: [[1, 9, 9, 9, 9, 9, 9, 9, 8]], player: { x: 0, y: 0, pitch: -0.15, heading: 0, tile: [0, 0], ...pose } };
    },
    press(keys, duration, remaining) {
      assert.ok(sampled);
      sampled = false;
      assert.ok(duration > 0 && duration <= 2400 && duration < remaining);
      presses.push(keys.join("+"));
      ms += duration + 330;
    },
  };
}

test("walk path detours around a blocked centre on staggered rows and respects reach", async () => {
  // East is blocked. Go southeast, east, northeast; the reverse path uses odd-row NW.
  const grid = [[2, 0, 4], [17, 40, 0]];
  assert.deepEqual(findPath(grid, [0, 0], [2, 0]), [[0, 1], [1, 1], [2, 0]]);
  assert.deepEqual(findPath(grid, [2, 0], [0, 0]), [[1, 1], [0, 1], [0, 0]]);
  assert.deepEqual(findPath(grid, [0, 0], [1, 0], 1), []);
  assert.throws(() => findPath(grid, [0, 0], [1, 0], 0), /No walkable path/);
  const runner = fakeWalk({});
  await assert.rejects(walkTo({ session, target: "1,0", within: 0 }, {
    ...runner, read: () => ({ ...runner.read(), grid }),
  }), /No walkable path/);
  assert.deepEqual(runner.presses, []);
});

test("walk levels pitch, turns, runs and corrects drift until within one step", async () => {
  const runner = fakeWalk({ pitch: 0.23, heading: 0.4 }, { heading: 0.4 }, {}, { x: 16, y: 3 },
    { x: 16, y: 3, heading: -0.15 }, { x: 33, tile: [2, 0] });
  const player = await walkTo({ session, target: "2,0", run: true }, runner);
  assert.deepEqual(player.tile, [2, 0]);
  assert.deepEqual(runner.presses, ["ArrowDown", "ArrowRight", "Shift+w", "ArrowRight", "Shift+w"]);
  const near = fakeWalk({ x: 20 }, { x: 34, tile: [2, 0] });
  await walkTo({ session, target: "2,0", within: 0 }, near);
  assert.deepEqual(near.presses, ["w"]);
});

test("face follows the shortest arc to a staggered odd row without moving", async () => {
  // From (36,0) to (9,-9√3) the bearing is 7π/6, just past the π wrap.
  const runner = fakeWalk({ x: 36, heading: Math.PI, pitch: -0.8 }, { x: 36, heading: Math.PI },
    { x: 36, heading: 7 * Math.PI / 6 });
  const player = await walkTo({ session, target: "0,1", face: true }, runner);
  assert.equal(player.x, 36);
  assert.deepEqual(runner.presses, ["ArrowUp", "ArrowLeft"]);
});

test("walk stops when blocked, on timeout and outside walk mode", async () => {
  const options = { session, target: "8,0" };
  const stuck = fakeWalk({});
  await assert.rejects(walkTo(options, stuck), error => /Blocked/.test(error.message) && error.player.x === 0);
  // One back-off and replan after 2 s, then 4 s more without progress (2.4 s presses on a
  // straight run of 8 steps).
  assert.equal(stuck.presses.filter(p => p === "s").length, 1);
  assert.ok(stuck.now() >= 6000 && stuck.now() < 9000, stuck.now());
  const slow = fakeWalk({}, { x: 4 });
  await assert.rejects(walkTo({ ...options, timeout: 1200 }, slow), /Timed out/);
  assert.deepEqual(slow.presses, ["w"]);
  await assert.rejects(walkTo(options, { ...fakeWalk(), read: () => ({ mode: "map" }) }), /first person/);
  await assert.rejects(walkTo({ session, target: "1,2;" }, fakeWalk()), /Usage/);
});

test("walkTo and visit explain how to land from a sailing snapshot before steering", async () => {
  const runner = {
    now: () => 0,
    read: () => ({ mode: "sail", player: { tile: [0, 0] } }),
    press: () => assert.fail("steered while sailing"),
  };
  await assert.rejects(walkTo({ session, target: "1,0" }, runner), /sailing.*land with Q/i);
  await assert.rejects(visit({ session, ruin: 0 }, runner), /sailing.*land with Q/i);
});

test("place validates input and emits one JSON error without starting a browser", () => {
  assert.deepEqual(placeArgs(["--session", session, "Farm", "--near", "9,13", "--connect"]),
    { session, kind: "Farm", near: [9, 13], connect: true, pause: true });
  assert.equal(placeArgs(["--session", session, "Well", "--no-pause"]).pause, false);
  for (const args of [["Farm"], ["--session", session], ["--session", session, "Farm", "Well"],
    ["--session", session, "Farm", "--near", "1.5,2"]]) {
    assert.throws(() => placeArgs(args), /Usage/);
  }
  const child = spawnSync(process.execPath, [fileURLToPath(new URL("place.mjs", import.meta.url)), "Farm"],
    { encoding: "utf8", timeout: 5000 });
  assert.equal(child.status, 1);
  assert.match(JSON.parse(child.stdout).reason, /Usage/);
  assert.equal(child.stderr, "");
});

function fakePlace({ linked = false, fail = false, legal = true } = {}) {
  const site = { tile: [9, 13], stand: [9, 11] };
  const b = { tile: site.tile, kind: "Farm", connected: false };
  const roadTarget = { tile: [10, 16], stand: [10, 15] };
  const observations = [
    { panel: "none" },
    { panel: "palette", buildTargets: { Farm: { x: 10, y: 20 } } },
    { panel: "none", tool: "Farm", sites: [{ tile: [3, 5], stand: [3, 4] }, site] },
    { tool: "Farm", hover: site.tile, hoverLegal: legal, hoverReason: "step clear" },
    { buildings: [linked ? { kind: "Farm", tile: site.tile } : b], roads: { start: [10, 14] }, roadTarget },
    { tool: "road", hover: roadTarget.tile, hoverLegal: true, roads: { start: [10, 14] } },
    { buildings: [{ kind: "Farm", tile: site.tile }], roads: { start: null } },
  ];
  const commands = [], walks = [];
  return {
    walks, commands, observations,
    read: () => commands.at(-1)?.[0] === "wait"
      ? { mode: "walk", buildings: legal ? [b] : [], roads: { start: null } }
      : { mode: "walk", buildings: [], ...observations.shift() },
    input: batch => commands.push(...batch),
    screen: () => ({ x: 40, y: 100 }),
    walk(tile, face) {
      walks.push([tile, face]);
      if (fail && walks.length === 3) throw new Error("No path to flag");
    },
  };
}

test("place uses --near, stands and legal hovers, then verifies a new or shared connection", async () => {
  for (const linked of [false, true]) {
    const runner = fakePlace({ linked });
    const result = await place({ session, kind: "Farm", near: [9, 14], connect: true }, runner);
    assert.ok(result.elapsedMs >= 0);
    assert.deepEqual(result, { kind: "Farm", site: [9, 13], stand: [9, 11], connected: true, flag: [10, 14],
      connectedTo: linked ? null : [10, 16], roadLen: null, splits: [], distanceToNear: 1, elapsedMs: result.elapsedMs });
    assert.deepEqual(runner.walks, [[[9, 11], false], [[9, 13], true], [[10, 15], false], [[10, 16], true]].slice(0, linked ? 2 : 4));
    assert.equal(runner.commands.filter(c => c[1] === "down").length, linked ? 2 : 3);
  }
});

test("place connects a dig at the ruin's flag even when it is on the other side", async () => {
  // Legacy snapshot: no ruins list and the building reports the selected tile itself.
  const runner = fakePlace();
  const gate = [8, 12];
  const [, palette, selection, hover, built, road, done] = runner.observations;
  palette.buildTargets = { DigSite: { x: 10, y: 20 } };
  selection.tool = hover.tool = built.buildings[0].kind = done.buildings[0].kind = "DigSite";
  built.buildings[0].gate = built.roads.start = road.roads.start = gate;
  const result = await place({ session, kind: "DigSite", near: [9, 13], connect: true }, runner);
  assert.equal(result.connected, true);
  assert.deepEqual(result.flag, gate);
});

test("place follows the selected landmark to its yard and connects its reported flag", async () => {
  const runner = fakePlace();
  const [, palette, selection, hover, built, road, done] = runner.observations;
  const centre = hover.hover, yard = [11, 14], gate = [8, 12];
  const other = { kind: "DigSite", tile: [17, 21], gate: [16, 22], connected: false };
  const existing = { tile: [16, 20], dig: { site: other.tile, tier: 1, done: false } };
  palette.buildTargets = { DigSite: { x: 10, y: 20 } };
  selection.tool = hover.tool = "DigSite";
  hover.ruins = [existing, { tile: centre }];
  hover.buildings = [other];
  built.roads.start = road.roads.start = gate;
  for (const snapshot of [built, road, done]) {
    snapshot.ruins = [existing, { tile: centre, dig: { site: yard, tier: 1, done: false } }];
    snapshot.buildings = [other, { kind: "DigSite", tile: yard, gate, connected: snapshot === done }];
  }
  const result = await place({ session, kind: "DigSite", near: centre, connect: true }, runner);
  assert.deepEqual(result.site, centre);
  assert.deepEqual(result.flag, gate);
  assert.deepEqual(result.connectedTo, built.roadTarget.tile);
  assert.equal(result.connected, true);
  assert.equal(result.reason, undefined);
  assert.equal(result.retries, undefined);
  assert.equal(runner.commands.filter(c => c[1] === "down").length, 3);
});

test("place reports partial success and cancels road selection on failures", async () => {
  const options = { session, kind: "Farm", near: [9, 13], connect: true };
  const runner = fakePlace({ fail: true });
  const result = await place(options, runner);
  assert.equal(result.connected, false);
  assert.equal(result.reason, "No path to flag");
  assert.deepEqual(runner.commands.at(-2), ["press", "2"]);
  const illegal = fakePlace({ legal: false });
  assert.match((await place(options, illegal)).reason, /step clear/);
  assert.equal(illegal.commands.filter(c => c[1] === "down").length, 1); // only palette
  const manual = fakePlace();
  const placed = await place({ ...options, connect: false }, manual);
  assert.equal(placed.connected, false);
  assert.equal(placed.reason, undefined);
  assert.equal(manual.walks.length, 2);
});

test("place refreshes stale sites, skips previous tiles and stops after three", async () => {
  const options = { session, kind: "Farm", near: [9, 13], connect: true };
  for (const success of [true, false]) {
    const runner = fakePlace();
    const [first, second, third, fourth] = [9, 10, 11, 12].map(x => ({ tile: [x, 13], stand: [x, 11] }));
    const sites = [first, second, third, fourth];
    const illegal = ({ tile }) => ({ tool: "Farm", hover: tile, hoverLegal: false, hoverReason: "needs large site" });
    const refresh = { tool: "Farm", panel: "none", sites };
    runner.observations.splice(3, Infinity,
      illegal(first), refresh,
      // The road closed, even though the tile itself is still legal.
      { tool: "Farm", hover: second.tile, hoverLegal: true, sites: [first, third] }, refresh,
      success ? { tool: "Farm", hover: third.tile, hoverLegal: true, sites } : illegal(third),
      { buildings: [{ kind: "Farm", tile: third.tile }] });
    const result = await place(options, runner);
    assert.deepEqual(result.retries.map(r => r.tile), [first.tile, second.tile]);
    assert.deepEqual(result.site, third.tile);
    assert.equal(result.connected, success ? true : null);
    assert.equal(runner.walks.length, 6);
    assert.equal(runner.commands.filter(c => c[1] === "down").length, success ? 2 : 1);
    if (!success) assert.match(result.reason, /needs large site/);
  }
});

test("place never clicks a mismatched hover and retries after its timeout", async () => {
  const runner = fakePlace();
  const next = { tile: [8, 14], stand: [7, 14] };
  const read = runner.read;
  let missed = false;
  runner.read = () => {
    if (runner.walks.length !== 2) return read();
    // A legal neighbour remains under the cursor for the entire hover wait.
    missed = true;
    return { mode: "walk", panel: "none", tool: "Farm", hover: [9, 12], hoverLegal: true, sites: [next] };
  };
  runner.observations.splice(3, Infinity,
    { tool: "Farm", hover: next.tile, hoverLegal: true },
    { buildings: [{ kind: "Farm", tile: next.tile }] });
  const result = await place({ session, kind: "Farm", near: [9, 13], connect: true }, runner);
  assert.ok(missed);
  assert.deepEqual(result.site, next.tile);
  assert.match(result.retries[0].reason, /Timed out.*hover=9,12/);
  assert.equal(result.connected, true);
  assert.equal(runner.commands.filter(c => c[1] === "down").length, 2);
});

test("place tries one distinct linked flag, even if the nearest changed; never rebuilds", async () => {
  for (const [changed, success] of [[false, true], [true, true], [false, false]]) {
    const runner = fakePlace();
    const old = runner.observations[4];
    const next = { tile: [12, 14], stand: [11, 14] };
    const road = { ...old, tool: "road", hoverLegal: false, hoverReason: "no road path" };
    runner.observations.splice(5, 1,
      { ...road, hover: old.roadTarget.tile },
      { ...road, roadTarget: changed ? next : old.roadTarget, roadFallback: changed ? old.roadTarget : next },
      { ...road, hover: next.tile, hoverLegal: success });
    const result = await place({ session, kind: "Farm", near: [9, 13], connect: true }, runner);
    assert.deepEqual(result.site, [9, 13]);
    assert.deepEqual(result.retries.map(r => r.tile), [old.roadTarget.tile]);
    assert.deepEqual(runner.walks.slice(-2), [[next.stand, false], [next.tile, true]]);
    assert.equal(result.connected, success);
    assert.equal(runner.commands.filter(c => c[1] === "down").length, success ? 3 : 2);
    if (!success) {
      assert.match(result.reason, /Illegal road at 12,14/);
      assert.deepEqual(runner.commands.at(-2), ["press", "2"]);
    }
  }
});

test("Jev CLI is unavailable without credentials and never echoes input", () => {
  const entry = fileURLToPath(new URL("jev-ask.mjs", import.meta.url));
  const child = spawnSync(process.execPath, [entry, "Busy?", "Many sites", "Few sites"], {
    input: JSON.stringify(state), encoding: "utf8", timeout: 5000,
    env: { ...process.env, PATH: "", OPENCODE_API_KEY: "", ROADFOLK_PI_SDK: "" },
  });
  assert.equal(child.status, 0);
  assert.equal(child.stderr, "");
  assert.deepEqual(JSON.parse(child.stdout), { status: "unavailable" });
});

test("shared classifier forwards a typed question and suppresses provider errors", async () => {
  const question = { instructions: "Busy?", criteria: { true: "Many sites", false: "Few sites" } };
  const piRegistry = {
    findOfType: () => ({}),
    classify: async (_, payload) => {
      assert.deepEqual(payload, { state, questions: { check: { ...question, type: "bool" } } });
      return { stopReason: "stop", answers: { check: { type: "bool", probability: 0 } } };
    },
  };
  assert.deepEqual(await askJev(state, "check", question, { piRegistry }), { status: "advisory", p: 0 });
  piRegistry.classify = async () => { throw new Error("do not echo"); };
  assert.deepEqual(await askJev(state, "check", question, { piRegistry }), { status: "unavailable" });
});

// The tiles round (x, y) in walk graph bit order: neighbours E, SE, SW, W, NW, NE, then the
// diagonals between each and the next.
function around(x, y) {
  const right = x + y % 2;
  const adjacent = [[x + 1, y], [right, y + 1], [right - 1, y + 1], [x - 1, y], [right - 1, y - 1], [right, y - 1]];
  // A diagonal is the neighbour in direction d + 1 of the neighbour in direction d.
  const diagonals = adjacent.map(([c, r], d) => {
    const right2 = c + r % 2;
    return [[c + 1, r], [right2, r + 1], [right2 - 1, r + 1], [c - 1, r], [right2 - 1, r - 1], [right2, r - 1]][(d + 1) % 6];
  });
  return [...adjacent, ...diagonals];
}

// Every tile open, every edge to a tile on the map present, diagonals included unless `plain`.
function openGrid(width, height, plain = false) {
  return Array.from({ length: height }, (_, y) => Array.from({ length: width }, (_, x) =>
    around(x, y).reduce((bits, [c, r], d) =>
      (!plain || d < 6) && c >= 0 && r >= 0 && c < width && r < height ? bits | (1 << d) : bits, 0)));
}

test("straight runs follow hex directions or run 30° between two, only along open edges", () => {
  const grid = openGrid(10, 10);
  assert.equal(straightRun(grid, [1, 4], [6, 4]), 5);
  // 30° between E and SE from (2,2): (3,3), then (5,4). The first one's flanks are (3,2) and (2,3).
  assert.equal(straightRun(grid, [2, 2], [3, 3]), 1);
  assert.equal(straightRun(grid, [2, 2], [5, 4]), 2);
  assert.equal(straightRun(grid, [2, 2], [5, 5]), 0, "not on a hex line or a diagonal");
  assert.equal(straightRun(grid, [2, 2], [2, 2]), 0);
  // Close the second diagonal, (3,3) to (5,4) (bit 6, between E and SE): only the first is left.
  const cut = structuredClone(grid);
  cut[3][3] &= ~(1 << 6);
  assert.equal(straightRun(cut, [2, 2], [5, 4]), 0);
  assert.equal(straightRun(cut, [2, 2], [3, 3]), 1);
  // Trunks on both flanks, B = (3,2) and D = (2,3), with no edges at all: the game still
  // vouches for the diagonal between them, half a step from both. A hex line through one fails.
  const trees = structuredClone(grid);
  trees[2][3] = trees[3][2] = 0;
  assert.equal(straightRun(trees, [2, 2], [5, 4]), 2);
  assert.equal(straightRun(trees, [2, 2], [5, 2]), 0);
  assert.deepEqual([hexDistance([2, 2], [5, 4]), hexDistance([7, 1], [7, 9]), hexDistance([3, 3], [3, 3])], [4, 8, 0]);
});

test("routes slip between trunks on diagonals and measure them √3 steps long", () => {
  // Column 3 of a 7×7 graph is a belt of trees, closed from top to bottom: no tile of it and no
  // edge into it. Without diagonals there is no way across.
  const belt = (grid, keep) => grid.map((row, y) => row.map((bits, x) => x === 3 ? 0 :
    around(x, y).reduce((out, [c], d) => {
      const crosses = c === 3 || (d >= 6 && (x < 3) !== (c < 3));
      return crosses && !(keep?.[0] === x && keep?.[1] === y && keep?.[2] === d) ? out & ~(1 << d) : out;
    }, bits)));
  assert.throws(() => findPath(belt(openGrid(7, 7, true)), [1, 3], [5, 3]), /No walkable path/);
  // One diagonal from (2,3) between the trunks on (3,3) and (3,4) to (4,4) (E then SE, bit 6).
  assert.deepEqual(around(2, 3)[6], [4, 4]);
  const gap = belt(openGrid(7, 7), [2, 3, 6]);
  const route = findPath(gap, [1, 3], [5, 3]);
  const at = route.findIndex(([x, y]) => x === 4 && y === 4);
  assert.deepEqual(route[at - 1], [2, 3], JSON.stringify(route));
  assert.throws(() => findPath(gap, [5, 3], [1, 3]), /No walkable path/, "the reverse bit is another edge");
  // In the open a diagonal never stands in for two steps along a line: E, E stays E, E.
  assert.deepEqual(findPath(openGrid(7, 7), [1, 3], [3, 3]), [[2, 3], [3, 3]]);
  // But it is the shorter way to the tile beyond two neighbours.
  assert.deepEqual(findPath(openGrid(7, 7), [2, 2], [3, 3]), [[3, 3]]);
});


test("walk cuts a zigzag with one turn and one run, and a long route gets a longer budget", async () => {
  const grid = openGrid(12, 12);
  // Due south from (7,1) to (7,9): without diagonals the route zigzags SE and SW; with them it
  // is 4 diagonals in a line.
  const goal = coordinates([7, 9]);
  const from = coordinates([7, 1]);
  const presses = [];
  let ms = 0, pose = { ...from, heading: Math.atan2(goal.y - from.y, goal.x - from.x), pitch: -0.15, tile: [7, 1] };
  const runner = {
    now: () => ms,
    read: () => ({ mode: "walk", grid, player: { ...pose } }),
    press(keys, duration) {
      presses.push(keys.join("+"));
      ms += duration + 330;
      if (keys.includes("w")) pose = { ...pose, ...goal, tile: [7, 9] };
    },
  };
  const zigzag = findPath(openGrid(12, 12, true), [7, 1], [7, 9]);
  assert.equal(zigzag.length, 8);
  assert.ok(zigzag.some(([c]) => c !== 7), "the hex route leaves the straight line");
  assert.equal(straightRun(openGrid(12, 12, true), [7, 1], [7, 9]), 0);
  assert.deepEqual(findPath(grid, [7, 1], [7, 9]), [[7, 3], [7, 5], [7, 7], [7, 9]]);
  assert.equal(straightRun(grid, [7, 1], [7, 9]), 4);
  const player = await walkTo({ session, target: "7,9", run: true, within: 0 }, runner);
  assert.deepEqual(player.tile, [7, 9]);
  assert.deepEqual(presses, ["Shift+w"]);

  // 41 steps east, walking (16 units a second): more than the plain 30 s, within 2 s a step
  // plus 10 s.
  const wide = openGrid(45, 1).map(row => row.map(bits => bits & 0b1001));
  let at = 0;
  ms = 0;
  const slow = {
    now: () => ms,
    read: () => ({ mode: "walk", grid: wide, player: { ...coordinates([at, 0]), heading: 0, pitch: -0.15, tile: [at, 0] } }),
    press(keys, duration) { ms += duration + 330; at = Math.min(41, at + Math.max(1, Math.floor(duration / 1000 * 16 / 18))); },
  };
  await walkTo({ session, target: "41,0", within: 0 }, slow);
  assert.ok(ms > 30000 && ms < 41 * 2000 + 10000, ms);
  at = 0;
  ms = 0;
  await assert.rejects(walkTo({ session, target: "41,0", within: 0, timeout: 30000 }, slow), /Timed out/);
});

test("visit walks to a ruin's view and looks at it, or into a region, from the snapshot", async () => {
  const ruins = [{ kind: "Watchtower", title: "the Tower of Ar", tile: [6, 2], radius: 1, region: 1, view: { stand: [3, 2], pitch: 0.1 } },
    { kind: "Shrine", title: "the Shrine of Os", tile: [9, 9], radius: 3, region: 2, view: null }];
  const regions = [{ id: 0, name: "Home", near: [0, 0] }, { id: 1, name: "Heights", near: [4, 2] }, { id: 2, name: "Woods", near: null }];
  const grid = openGrid(10, 4);
  let pose = { ...coordinates([1, 2]), heading: 0, pitch: -0.15, tile: [1, 2] }, ms = 0;
  const pitches = [];
  // The fake walker steps straight onto `goal` when it walks, and looks at the ruin from (3,2)
  // facing east at pitch 0 or so.
  let goal = [3, 2];
  const steer = {
    now: () => ms,
    read: () => {
      const looking = pose.tile[0] === 3 && Math.abs(pose.heading) < 0.1 && Math.abs(pose.pitch) < 0.05;
      return { mode: "walk", grid, ruins, regions, player: { ...pose, region: pose.tile[0] >= 4 ? 1 : 0, facingRuin: looking ? 0 : null } };
    },
    press(keys, duration) {
      ms += duration + 330;
      if (keys.includes("w")) pose = { ...pose, ...coordinates(goal), tile: goal };
      if (keys[0] === "ArrowUp") pose.pitch += duration / 1000 * 1.4;
      if (keys[0] === "ArrowDown") pose.pitch -= duration / 1000 * 1.4;
      pitches.push(Number(pose.pitch.toFixed(2)));
    },
  };
  const seen = await visit({ session, ruin: 0 }, steer);
  // The view's pitch (0.1) misses in this fake; the first retry (0.1 - 0.1) looks at it.
  assert.deepEqual([seen.ruin, seen.title, seen.looking, seen.onStand], [0, "the Tower of Ar", true, true]);
  assert.deepEqual(seen.stand, [3, 2]);
  assert.ok(pitches.some(p => Math.abs(p - 0.1) < 0.05) && Math.abs(seen.player.pitch) < 0.05, String(pitches));
  await assert.rejects(visit({ session, ruin: 1 }, steer), /No reachable viewpoint of ruin 1 \(the Shrine of Os\)/);
  await assert.rejects(visit({ session, ruin: 5 }, steer), /No ruin 5; the snapshot lists 2/);
  goal = [4, 2];
  const entered = await visit({ session, region: 1 }, steer);
  assert.deepEqual([entered.region, entered.name, entered.entered], [1, "Heights", true]);
  await assert.rejects(visit({ session, region: 2 }, steer), /No reachable tile inside region 2 \(Woods\)/);
  await assert.rejects(visit({ session, ruin: 0, region: 1 }, steer), /Usage/);
  await assert.rejects(visit({ session }, steer), /Usage/);
});
