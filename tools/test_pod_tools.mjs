// The hub-pod options of place.mjs and place-flag.mjs (--near with a focus, --connect-to,
// --spread, --split, --new) and the road maths in steer.mjs, against a small fake game.
import assert from "node:assert/strict";
import { test } from "node:test";
import { place, placeArgs, rankSites } from "./place.mjs";
import { placeFlag, placeFlagArgs, rankOpenSites } from "./place-flag.mjs";
import { branchFlags, gateOf, hexDistance, nearer, planSplits, podStep, roadChain, roadPath, turnAbout } from "./steer.mjs";

const session = "scout";
const same = (a, b) => a?.[0] === b?.[0] && a?.[1] === b?.[1];
const key = tile => tile.join();

// Roads run along one row here: the tiles from `a` to `b`, both included.
const line = (a, b) => {
  const step = Math.sign(b[0] - a[0]);
  return Array.from({ length: Math.abs(b[0] - a[0]) + 1 }, (_, i) => [a[0] + i * step, a[1]]);
};

/**
 * A walk-mode game with flags, roads and a focus. `sites(focus)` gives the Well sites for the
 * focus (with `gate`, `roadLen`, `linkTo`); `open` the open flag sites. Placing a Well adds its
 * flag and starts a road there, as the game does; 1 selects flags, 2 roads, b the palette. The
 * mouse hovers tile (x/10, y/10).
 */
function podGame({ flags = [[20, 10]], roads = [], sites = () => [], open = [], buildings = [], focus = true, podPlan } = {}) {
  const g = { mode: "walk", paused: true, panel: "none", tool: "inspect", hover: null, hoverLegal: false, start: null, focus: null };
  const flagSet = new Map(flags.map(f => [key(f), f]));
  const log = [], clicks = [], focuses = [];
  let mouse = null;
  buildings = [{ kind: "Headquarters", tile: [19, 9] }, ...buildings];
  const splits = () => roads.flatMap(r => r.path.slice(1, -1)
    .filter(t => [...flagSet.values()].every(f => hexDistance(f, t) >= 2))
    .map(t => ({ tile: t, stand: [t[0], t[1] + 2], road: r.ends })));
  const listed = () => g.tool === "Well" ? sites(g.focus).filter(s => !buildings.some(b => same(b.tile, s.tile)))
    : g.tool === "flag" ? splits() : undefined;
  const openSites = () => g.tool === "flag" && g.focus ? open.filter(s => !flagSet.has(key(s.tile))) : undefined;
  const targets = () => [...flagSet.values()].filter(f => !same(f, g.start)).map(f => ({ tile: f, stand: [f[0], f[1] + 2] }));
  function refresh() {
    g.hover = mouse && g.panel === "none" ? [mouse.x / 10, mouse.y / 10] : null;
    const at = list => list?.some(s => same(s.tile, g.hover));
    g.hoverLegal = !!g.hover && (g.tool === "road" ? flagSet.has(key(g.hover)) && !same(g.hover, g.start)
      : !!(at(listed()) || at(openSites())));
  }
  function snapshot() {
    const s = {
      mode: g.mode, paused: g.paused, panel: g.panel, tool: g.tool, hover: g.hover, hoverLegal: g.hoverLegal,
      roads: { segments: roads.length, flags: flagSet.size, start: g.start },
      buildings: buildings.map(b => ({ ...b, connected: b.kind === "Headquarters" || roads.some(r => r.ends.some(e => same(e, gateOf(b.tile)))) })),
      congestion: [],
    };
    if (g.focus) s.focus = g.focus;
    if (podPlan) s.podPlan = podPlan;
    if (listed()) s.sites = listed();
    if (openSites()) s.openSites = openSites();
    if (g.panel === "palette") s.buildTargets = { Well: { x: 2000, y: 2000 } };
    if (g.start) {
      s.roadTargets = targets();
      [s.roadTarget, s.roadFallback] = s.roadTargets;
    }
    return structuredClone(s);
  }
  function press(k) {
    if (k === "1") Object.assign(g, { tool: "flag", panel: "none" });
    if (k === "2") Object.assign(g, g.start ? { start: null } : { tool: "road", panel: "none" });
    if (k === "b") g.panel = g.panel === "palette" ? "none" : "palette";
    if (k === "Escape") g.tool = "inspect";
    if (k === "Space") g.paused = !g.paused;
  }
  function down() {
    clicks.push({ hover: g.hover, tool: g.tool });
    if (g.panel === "palette" && mouse?.x === 2000) return Object.assign(g, { tool: "Well", panel: "none" });
    if (!g.hoverLegal) return;
    const tile = g.hover;
    if (g.tool === "Well") {
      buildings.push({ kind: "Well", tile });
      const gate = gateOf(tile);
      flagSet.set(key(gate), gate);
      Object.assign(g, { tool: "road", start: gate });
    } else if (g.tool === "road" && !g.start) {
      g.start = tile;
    } else if (g.tool === "road") {
      roads.push({ ends: [g.start, tile], path: line(g.start, tile) });
      g.start = null;
    } else if (g.tool === "flag") {
      flagSet.set(key(tile), tile);
      const i = roads.findIndex(r => r.path.slice(1, -1).some(t => same(t, tile)));
      if (i >= 0) {
        const { ends, path } = roads[i], at = path.findIndex(t => same(t, tile));
        roads.splice(i, 1, { ends: [ends[0], tile], path: path.slice(0, at + 1) }, { ends: [tile, ends[1]], path: path.slice(at) });
      }
    }
  }
  return {
    g, log, clicks, focuses, roads, flagSet,
    read: () => snapshot(),
    full: () => ({ ...snapshot(), roads: { ...snapshot().roads, paths: structuredClone(roads) } }),
    input(commands) {
      for (const [kind, action, x, y] of commands) {
        log.push([kind, action, x, y].filter(v => v !== undefined).join(" "));
        if (kind === "press") press(action);
        else if (kind === "mouse" && action === "move") mouse = { x: Number(x), y: Number(y) };
        else if (kind === "mouse" && action === "down") down();
        refresh();
      }
    },
    screen: tile => ({ x: tile[0] * 10, y: tile[1] * 10 }),
    walk(target, face, timeout, within = 0) { log.push(`walk ${target} ${face ? "face" : `within ${within}`}`); },
    focus: focus ? spec => { focuses.push(spec); g.focus = spec; return true; } : undefined,
  };
}

test("steer: hex distance on odd-r rows, flags, road paths and the 2–3 step split plan", () => {
  assert.equal(hexDistance([32, 33], [32, 29]), 4);
  assert.equal(hexDistance([31, 30], [32, 29]), 2);
  assert.equal(hexDistance([33, 30], [32, 29]), 1);
  assert.equal(hexDistance([30, 29], [34, 28]), 4);
  assert.deepEqual(gateOf([30, 29]), [31, 30]);
  // 28,30 and 26,31 are both √7 from 28,33: the tie goes to the lower row, as in sim::pods.
  assert.deepEqual([[26, 31], [30, 34], [28, 30]].toSorted(nearer([28, 33])), [[30, 34], [28, 30], [26, 31]]);
  assert.deepEqual(gateOf([30, 28]), [30, 29]);
  const paths = [{ ends: [[1, 1], [4, 1]], path: line([1, 1], [4, 1]) }];
  assert.deepEqual(roadPath(paths, [4, 1], [1, 1]), line([4, 1], [1, 1]));
  assert.equal(roadPath(paths, [4, 1], [9, 9]), null);
  // A split road is a chain of flags with two roads each; a branch ends it.
  const chained = [{ ends: [[1, 1], [4, 1]] }, { ends: [[6, 1], [4, 1]] }, { ends: [[6, 1], [9, 1]] }, { ends: [[9, 1], [9, 5]] }];
  assert.deepEqual(roadChain(chained, [1, 1], [9, 1]), [[1, 1], [4, 1], [6, 1], [9, 1]]);
  assert.deepEqual(roadChain(chained, [9, 1], [4, 1]), [[9, 1], [6, 1], [4, 1]]);
  assert.equal(roadChain([...chained, { ends: [[6, 1], [6, 5]] }], [1, 1], [9, 1]), null);
  assert.equal(roadChain(chained, [1, 1], [7, 7]), null);
  const all = () => true;
  assert.deepEqual([2, 3, 4, 5, 6, 7, 8].map(n => planSplits(n, all)), [[], [], [2], [3], [2, 4], [3, 5], [2, 4, 6]]);
  // A tile that can't take a flag lengthens a segment instead.
  assert.deepEqual(planSplits(6, i => i !== 2 && i !== 4), [3]);
  assert.deepEqual(planSplits(5, () => false), []);
});

test("steer: a flag's branch is every flag reaching the HQ through it, without Bakery flags", () => {
  const road = (a, b) => ({ ends: [a, b], path: line(a, b) });
  const hq = [20, 10], hub = [24, 10], mill = [27, 10], farm = [30, 10], bakery = [24, 12];
  const state = {
    buildings: [{ kind: "Headquarters", tile: [19, 9] }, { kind: "Bakery", tile: [23, 11] }],
    roads: { paths: [road(hq, hub), road(hub, mill), road(mill, farm), { ends: [hub, bakery], path: [hub, [24, 11], bakery] }] },
  };
  assert.deepEqual(gateOf([23, 11]), bakery);
  assert.deepEqual(branchFlags(state, hub).map(key).sort(), [hub, mill, farm].map(key).sort());
  assert.deepEqual(branchFlags(state, mill).map(key).sort(), [mill, farm].map(key).sort());
  assert.deepEqual(branchFlags({ buildings: [], roads: { paths: [] } }, hub), []);
});

test("place parses --connect-to, --spread and --split; --connect and --connect-to exclude each other", () => {
  assert.deepEqual(placeArgs(["--session", session, "Farm", "--near", "31,28", "--connect-to", "31,28", "--spread", "4", "--split"]),
    { session, kind: "Farm", near: [31, 28], connect: false, pause: true, connectTo: [31, 28], spread: 4, split: true });
  for (const args of [["--session", session, "Farm", "--connect", "--connect-to", "1,2"],
    ["--session", session, "Farm", "--spread", "x"], ["--session", session, "Farm", "--spread=-1"],
    ["--session", session, "Farm", "--connect-to", "1;2"]]) {
    assert.throws(() => placeArgs(args), /Usage/);
  }
});

test("rankSites: spread keeps distance when it can, --connect-to ranks by road and field room", () => {
  const s = (col, row, extra = {}) => ({ tile: [col, row], stand: [col, row + 2], ...extra });
  const near = [10, 10];
  const sites = [s(10, 11), s(13, 10), s(18, 10)];
  assert.deepEqual(rankSites(sites, { near, spread: 4, others: [[11, 11]] }).map(x => key(x.tile)), ["18,10"]);
  // Nothing far enough: fall back to every listed site, nearest first.
  assert.deepEqual(rankSites(sites, { near, spread: 20, others: [[11, 11]] }).map(x => key(x.tile)), ["10,11", "13,10", "18,10"]);
  assert.equal(rankSites(sites), sites);

  const connectTo = [12, 12];
  const linked = [
    s(10, 11, { gate: gateOf([10, 11]), roadLen: 1, linkTo: connectTo }),
    s(11, 11, { gate: connectTo, roadLen: 0, linkTo: connectTo }), // its flag would be the target
    s(14, 10, { gate: gateOf([14, 10]), roadLen: 4, linkTo: connectTo }),
    s(9, 9, {}), // no road to the target
  ];
  assert.deepEqual(rankSites(linked, { kind: "Mill", near, connectTo }).map(x => key(x.tile)), ["10,11", "14,10"]);
  const farms = [
    s(1, 1, { roadLen: 2, linkTo: connectTo, room: 8 }),
    s(2, 1, { roadLen: 5, linkTo: connectTo, room: 20 }),
    s(3, 1, { roadLen: 4, linkTo: connectTo, room: 18 }),
  ];
  // 8 free tiles is too few while others have 12: then 5·2+6−60 = −44 against 4·2−54 = −46.
  assert.deepEqual(rankSites(farms, { kind: "Farm", near, connectTo }).map(x => key(x.tile)), ["3,1", "2,1"]);
});

test("rankOpenSites: a road to the trunk's end, four free sides, then nearest", () => {
  const near = [10, 10], to = [20, 10];
  const sites = [
    { tile: [10, 10], stand: [10, 12], free: 3, roadLen: 9, linkTo: to },
    { tile: [11, 10], stand: [11, 12], free: 5, roadLen: 8, linkTo: to },
    { tile: [10, 11], stand: [10, 13], free: 6 },
    { tile: [13, 10], stand: [13, 12], free: 4, roadLen: 6, linkTo: to },
  ];
  assert.deepEqual(rankOpenSites(sites, { near, connectTo: to }).map(x => key(x.tile)), ["11,10", "13,10"]);
  // Equally near: the lower row first.
  assert.deepEqual(rankOpenSites(sites, { near }).map(x => key(x.tile)), ["11,10", "10,11", "13,10"]);
});

test("place --connect-to builds at the shortest road, draws it to that flag and splits it 2–3", async () => {
  const hub = [20, 10];
  const sites = focus => focus?.to?.some(t => same(t, hub)) ? [
    { tile: [25, 9], stand: [25, 11], gate: [26, 10], roadLen: 6, linkTo: hub },
    { tile: [21, 9], stand: [21, 11], gate: [22, 10], roadLen: 9, linkTo: hub },
  ] : [];
  const game = podGame({ sites });
  const result = await place({ session, kind: "Well", near: [24, 9], connectTo: hub, split: true }, game);
  assert.equal(result.reason, undefined);
  assert.deepEqual(result.site, [25, 9]);
  assert.deepEqual(result.flag, [26, 10]);
  assert.deepEqual(result.connectedTo, hub);
  assert.equal(result.roadLen, 6);
  assert.deepEqual(result.splits, [[24, 10], [22, 10]]);
  assert.equal(result.distanceToNear, 1);
  assert.deepEqual(game.roads.map(r => r.path.length - 1), [2, 2, 2]);
  assert.deepEqual(game.focuses[0], { near: [24, 9], to: [hub] });
  assert.equal(game.focuses.at(-1), null, "clears the focus");
});

test("place --connect-to joins the flag's branch when the flag itself has no room", async () => {
  const hq = [20, 10], mill = [24, 10], farm = [28, 10];
  const game = podGame({ flags: [hq, mill, farm], roads: [{ ends: [hq, mill], path: line(hq, mill) }, { ends: [mill, farm], path: line(mill, farm) }],
    sites: focus => focus?.to?.length > 1 ? [{ tile: [31, 9], stand: [31, 11], gate: [32, 10], roadLen: 4, linkTo: farm }] : [] });
  const result = await place({ session, kind: "Well", near: [24, 10], connectTo: mill, split: true }, game);
  assert.equal(result.reason, undefined);
  assert.equal(result.viaBranch, true);
  assert.deepEqual(result.connectedTo, farm);
  assert.deepEqual(result.splits, [[30, 10]]);
  assert.deepEqual(game.focuses[1].to.map(key).sort(), [mill, farm].map(key).sort());

  const none = podGame({ sites: () => [] });
  const failed = await place({ session, kind: "Well", near: [24, 9], connectTo: hq }, none);
  assert.match(failed.reason, /No reachable Well site near 24,9 with a road path to 20,10/);
  assert.equal(none.clicks.filter(c => c.tool === "Well").length, 0);
});

test("place --connect-to needs a game with focus; --near alone still walks there on older builds", async () => {
  const old = podGame({ focus: false, sites: () => [{ tile: [3, 3], stand: [3, 5] }] });
  const refused = await place({ session, kind: "Well", connectTo: [20, 10] }, old);
  assert.match(refused.reason, /needs window.roadfolk.focus/);
  const walker = podGame({ focus: false, sites: () => [{ tile: [3, 3], stand: [3, 5] }] });
  const result = await place({ session, kind: "Well", near: [40, 40], connect: false }, walker);
  assert.ok(walker.log.includes("walk 40,40 within 2"), "walks towards --near before choosing");
  assert.deepEqual(result.site, [3, 3]);
  assert.equal(result.distanceToNear, hexDistance([3, 3], [40, 40]));
});

test("place-flag parses --new with --near, --connect-to and --split", () => {
  assert.deepEqual(placeFlagArgs(["--session", session, "--new", "--near", "32,29", "--connect-to", "32,33", "--split"]),
    { session, near: [32, 29], busiest: false, pause: true, create: true, connectTo: [32, 33], split: true });
  for (const args of [["--session", session, "--new"], ["--session", session, "--new", "--near", "1,2", "--split"],
    ["--session", session, "--new", "--near", "1,2", "3,4"], ["--session", session, "--near", "1,2"],
    ["--session", session, "--new", "--busiest", "--near", "1,2"]]) {
    assert.throws(() => placeFlagArgs(args), /Usage/);
  }
});

test("place-flag --new places an open flag near the point, draws the trunk and splits it", async () => {
  const hq = [20, 10];
  const open = [
    { tile: [27, 10], stand: [27, 12], free: 3, roadLen: 7, linkTo: hq },
    { tile: [26, 10], stand: [26, 12], free: 6, roadLen: 6, linkTo: hq },
  ];
  const game = podGame({ flags: [hq], open });
  const result = await placeFlag({ session, near: [27, 10], create: true, connectTo: hq, split: true }, game);
  assert.equal(result.reason, undefined);
  assert.deepEqual(result.flag, [26, 10]); // four free sides beat the nearer tile
  assert.equal(result.distanceToNear, 1);
  assert.deepEqual(result.connectedTo, hq);
  assert.equal(result.roadLen, 6);
  assert.deepEqual(result.splits, [[24, 10], [22, 10]]);
  assert.deepEqual(game.roads.map(r => r.path.length - 1), [2, 2, 2]);
  assert.equal(game.g.tool, "inspect");
  assert.equal(game.focuses.at(-1), null);

  const plain = podGame({ flags: [hq], open });
  const alone = await placeFlag({ session, near: [27, 10], create: true }, plain);
  assert.deepEqual([alone.flag, alone.connectedTo, alone.roadLen, alone.splits], [[26, 10], null, null, []]);
  assert.equal(plain.roads.length, 0);

  const blocked = podGame({ flags: [hq], open: [{ tile: [26, 10], stand: [26, 12], free: 6 }] });
  const failed = await placeFlag({ session, near: [26, 10], create: true, connectTo: hq }, blocked);
  assert.match(failed.reason, /No open flag site near 26,10 with a road path to 20,10/);
});

test("a split that misses its hover twice is planned around; --split-road finishes a split road", async () => {
  const hq = [20, 10];
  const open = [{ tile: [26, 10], stand: [26, 12], free: 6, roadLen: 6, linkTo: hq }];
  const game = podGame({ flags: [hq], open });
  // The first planned split, 24,10, never shows under the cursor.
  const screen = game.screen;
  game.screen = tile => same(tile, [24, 10]) ? { x: 250, y: 100 } : screen(tile);
  const result = await placeFlag({ session, near: [26, 10], create: true, connectTo: hq, split: true }, game);
  assert.equal(result.reason, undefined);
  assert.deepEqual(result.splits, [[23, 10]]);
  assert.deepEqual(game.roads.map(r => r.path.length - 1), [3, 3]);
  assert.equal(game.log.filter(l => l === "mouse move 250 100").length, 2, "aimed twice before giving up on the tile");

  const a = [20, 10], b = [32, 10];
  const split = podGame({ flags: [a, [24, 10], b], roads: [{ ends: [a, [24, 10]], path: line(a, [24, 10]) },
    { ends: [[24, 10], b], path: line([24, 10], b) }] });
  const done = await placeFlag({ session, near: null, busiest: false, splitRoad: [a, b] }, split);
  assert.equal(done.reason, undefined);
  assert.equal(done.roadLen, 12);
  assert.deepEqual(done.splits, [[22, 10], [26, 10], [28, 10], [30, 10]]);
  assert.ok(split.roads.every(r => r.path.length - 1 <= 3));
  const again = await placeFlag({ session, near: null, busiest: false, splitRoad: [b, a] }, split);
  assert.deepEqual([again.reason, again.splits], [undefined, []]);
  assert.deepEqual(placeFlagArgs(["--session", session, "--split-road", "34,45", "--to", "34,36"]),
    { session, near: null, busiest: false, pause: true, splitRoad: [[34, 45], [34, 36]] });
  assert.throws(() => placeFlagArgs(["--session", session, "--split-road", "34,45"]), /Usage/);
  // A segment whose only split tile sits beside another flag stays as it is.
  const crowded = podGame({ flags: [a, [24, 10], [22, 11]], roads: [{ ends: [a, [24, 10]], path: line(a, [24, 10]) }] });
  const kept = await placeFlag({ session, near: null, busiest: false, splitRoad: [a, [24, 10]] }, crowded);
  assert.deepEqual([kept.reason, kept.splits, kept.unsplit], [undefined, [], [[a, [24, 10], 4]]]);
  const missing = await placeFlag({ session, near: null, busiest: false, splitRoad: [a, [40, 40]] }, split);
  assert.match(missing.reason, /No road or split road between 20,10 and 40,40/);
});

test("place-flag COL,ROW lists split sites round that tile through the focus", async () => {
  const a = [20, 10], b = [30, 10];
  const game = podGame({ flags: [a, b], roads: [{ ends: [a, b], path: line(a, b) }] });
  const result = await placeFlag({ session, near: [27, 10] }, game);
  assert.equal(result.reason, undefined);
  assert.deepEqual(result.flag, [27, 10]);
  assert.equal(result.distanceToNear, 0);
  assert.deepEqual(game.focuses[0], { near: [27, 10], to: [] });
  assert.equal(game.focuses.at(-1), null);
});

// A podPlan as the ?agent snapshot gives it (sim::pods), in the fake game's coordinates.
const plan = {
  ready: true, fits: true, hq: [20, 10], farms: 7,
  pods: [
    { hub: [26, 10], trunk: 6, bakery: [25, 11], mill: [21, 9], millFlag: [22, 10], well: [25, 9], farms: [[30, 8], [33, 8], [36, 8], [39, 8]] },
    { hub: [14, 10], trunk: 6, bakery: [13, 11], mill: [15, 9], millFlag: [16, 10], well: [13, 9], farms: [[10, 8], [7, 8], [4, 8]] },
  ],
};

test("podStep reads hubs, leaves and the next planned Farm from podPlan", () => {
  assert.deepEqual(podStep(plan, 1, "hub"), { near: [26, 10], connectTo: [20, 10], prefer: [26, 10] });
  assert.deepEqual(podStep(plan, 2, "Mill"), { near: [14, 10], connectTo: [14, 10], prefer: [15, 9] });
  const mills = [{ kind: "Mill", tile: [21, 9] }, { kind: "Mill", tile: [15, 9] }];
  assert.deepEqual(podStep(plan, 1, "Farm", [...mills, { kind: "Farm", tile: [30, 8] }, { kind: "Well", tile: [33, 8] }]),
    { near: [22, 10], connectTo: [22, 10], spread: 4, prefer: [33, 8] });
  assert.throws(() => podStep(plan, 2, "Farm", [...mills, ...plan.pods[1].farms.map(tile => ({ kind: "Farm", tile }))]),
    /Pod 2's 3 planned Farms are all placed/);
  assert.throws(() => podStep(plan, 2, "Farm", [{ kind: "Mill", tile: [16, 9] }]), /Mill isn't at its planned tile 15,9/);
  assert.throws(() => podStep(undefined, 1, "hub"), /No podPlan/);
  assert.throws(() => podStep({ ready: false, stage: "pairs" }, 1, "hub"), /not ready/);
  assert.throws(() => podStep({ ready: true, fits: false, reason: "no layout kept both Bakeries running" }, 1, "hub"), /doesn't fit this map: no layout/);
  assert.throws(() => podStep(plan, 3, "hub"), /No pod 3/);
  assert.throws(() => podStep(plan, 1, "Quarry"), /not Quarry/);
});

test("--pod parses alone; the planned tile goes first when it is listed with a road", () => {
  assert.deepEqual(placeArgs(["--session", session, "Mill", "--pod", "2", "--split"]),
    { session, kind: "Mill", near: null, connect: false, pause: true, pod: 2, split: true });
  assert.deepEqual(placeFlagArgs(["--session", session, "--new", "--pod", "1", "--split"]),
    { session, near: null, busiest: false, pause: true, create: true, connectTo: null, split: true, pod: 1 });
  for (const args of [["--session", session, "Mill", "--pod", "3"], ["--session", session, "Mill", "--pod", "1", "--near", "1,2"],
    ["--session", session, "Farm", "--pod", "1", "--spread", "4"], ["--session", session, "Mill", "--pod", "1", "--connect"]]) {
    assert.throws(() => placeArgs(args), /Usage/);
  }
  for (const args of [["--session", session, "--pod", "1"], ["--session", session, "--new", "--pod", "1", "--near", "1,2"],
    ["--session", session, "--new", "--pod", "x"]]) {
    assert.throws(() => placeFlagArgs(args), /Usage/);
  }
  const s = (col, row, extra) => ({ tile: [col, row], stand: [col, row + 2], ...extra });
  const to = [12, 12];
  const sites = [s(10, 11, { roadLen: 1, linkTo: to }), s(14, 10, { roadLen: 4, linkTo: to }), s(9, 9, {})];
  assert.deepEqual(rankSites(sites, { kind: "Mill", near: to, connectTo: to, prefer: [14, 10] }).map(x => key(x.tile)), ["14,10", "10,11"]);
  // Not listed with a road: the usual order.
  assert.deepEqual(rankSites(sites, { kind: "Mill", near: to, connectTo: to, prefer: [9, 9] }).map(x => key(x.tile)), ["10,11", "14,10"]);
  const open = [{ tile: [11, 10], free: 5, roadLen: 8, linkTo: to }, { tile: [13, 10], free: 3, roadLen: 6, linkTo: to }];
  assert.deepEqual(rankOpenSites(open, { near: [10, 10], connectTo: to, prefer: [13, 10] }).map(x => key(x.tile)), ["13,10", "11,10"]);
});

test("place-flag --new --pod puts the planned hub down with its trunk; place --pod takes the planned leaf", async () => {
  const hq = [20, 10];
  const open = [
    { tile: [25, 10], stand: [25, 12], free: 6, roadLen: 5, linkTo: hq },
    { tile: [26, 10], stand: [26, 12], free: 4, roadLen: 6, linkTo: hq },
  ];
  const game = podGame({ flags: [hq], open, podPlan: plan });
  const hub = await placeFlag({ session, near: null, busiest: false, create: true, connectTo: null, split: true, pod: 1 }, game);
  assert.equal(hub.reason, undefined);
  assert.deepEqual([hub.flag, hub.pod, hub.planned, hub.connectedTo, hub.roadLen], [[26, 10], 1, true, hq, 6]);
  assert.deepEqual(game.focuses[0], { near: [26, 10], to: [hq] });

  const sites = focus => focus?.to?.some(t => same(t, [26, 10])) ? [
    { tile: [27, 9], stand: [27, 11], gate: [28, 10], roadLen: 2, linkTo: [26, 10] },
    { tile: [25, 9], stand: [25, 11], gate: [26, 10], roadLen: 0, linkTo: [26, 10] },
    { tile: [29, 9], stand: [29, 11], gate: [30, 10], roadLen: 4, linkTo: [26, 10] },
  ] : [];
  const leaf = podGame({ flags: [hq, [26, 10]], roads: [{ ends: [hq, [26, 10]], path: line(hq, [26, 10]) }], sites, podPlan: plan });
  // The planned Well, 25,9, has its flag on the hub itself, so it isn't listed: after one more look
  // from the hub the call stops instead of building somewhere the trials never saw.
  const well = await place({ session, kind: "Well", connect: false, split: true, pod: 1 }, leaf);
  assert.match(well.reason, /Planned Well site 25,9 isn't listed with a road to 26,10 or its branch: the map differs from podPlan/);
  assert.ok(leaf.log.includes("walk 26,10 within 0"));
  assert.equal(leaf.clicks.filter(c => c.tool === "Well").length, 0);
  const moved = { ...plan, pods: [{ ...plan.pods[0], well: [29, 9] }, plan.pods[1]] };
  const planned = podGame({ flags: [hq, [26, 10]], roads: [{ ends: [hq, [26, 10]], path: line(hq, [26, 10]) }], sites, podPlan: moved });
  const far = await place({ session, kind: "Well", connect: false, split: true, pod: 1 }, planned);
  assert.deepEqual([far.reason, far.site, far.planned, far.roadLen, far.splits], [undefined, [29, 9], true, 4, [[28, 10]]]);

  const unready = await place({ session, kind: "Well", connect: false, pod: 1 }, podGame({ podPlan: { ready: false } }));
  assert.match(unready.reason, /podPlan is not ready/);
});

test("--pod looks at a planned tile again from other sides after a missed hover and never takes another", async () => {
  // Cube rotations about 29,9: the far side of 29,11 is 29,7; a third of a turn on is 28,8.
  assert.deepEqual(turnAbout([29, 9], [29, 11], 3), [29, 7]);
  assert.deepEqual(turnAbout([29, 9], [29, 11], 2), [28, 8]);
  assert.deepEqual(turnAbout([29, 9], [29, 11], 6), [29, 11]);
  assert.deepEqual(turnAbout([30, 10], [31, 10], 1), [30, 11]);
  const hq = [20, 10], hub = [26, 10];
  const sites = focus => focus?.to?.some(t => same(t, hub)) ? [
    { tile: [27, 9], stand: [27, 11], gate: [28, 10], roadLen: 2, linkTo: hub },
    { tile: [29, 9], stand: [29, 11], gate: [30, 10], roadLen: 4, linkTo: hub },
  ] : [];
  const moved = { ...plan, pods: [{ ...plan.pods[0], well: [29, 9] }, plan.pods[1]] };
  const leaf = (misses) => {
    const game = podGame({ flags: [hq, hub], roads: [{ ends: [hq, hub], path: line(hq, hub) }], sites, podPlan: moved });
    // The planned Well, 29,9, shows the tile in front of it under the cursor `misses` times.
    const screen = game.screen;
    let left = misses;
    game.screen = tile => same(tile, [29, 9]) && left-- > 0 ? { x: 270, y: 90 } : screen(tile);
    return game;
  };
  const once = leaf(1);
  const well = await place({ session, kind: "Well", connect: false, pod: 1 }, once);
  assert.deepEqual([well.reason, well.site, well.planned, well.retries.length], [undefined, [29, 9], true, 1]);
  assert.ok(once.log.includes("walk 29,7 within 2"), "walks to the far side before aiming again");
  const never = leaf(9);
  const failed = await place({ session, kind: "Well", connect: false, pod: 1 }, never);
  assert.match(failed.reason, /hover at 29,9/);
  assert.equal(failed.retries.length, 2);
  assert.ok(never.log.includes("walk 28,8 within 2"));
  assert.equal(never.clicks.filter(c => c.tool === "Well").length, 0, "no other site is clicked");

  const open = [
    { tile: [25, 10], stand: [25, 12], free: 6, roadLen: 5, linkTo: hq },
    { tile: [26, 10], stand: [26, 12], free: 4, roadLen: 6, linkTo: hq },
  ];
  const flags = podGame({ flags: [hq], open, podPlan: plan });
  const screen = flags.screen;
  let left = 1;
  flags.screen = tile => same(tile, hub) && left-- > 0 ? { x: 250, y: 100 } : screen(tile);
  const placed = await placeFlag({ session, near: null, busiest: false, create: true, connectTo: null, pod: 1 }, flags);
  assert.deepEqual([placed.reason, placed.flag, placed.planned, placed.retries.length], [undefined, hub, true, 1]);
  assert.ok(flags.log.includes(`walk ${turnAbout(hub, [26, 12], 3)} within 2`));
});

test("a road end that misses its hover is aimed at again from the flag's far side", async () => {
  const hq = [20, 10];
  const open = [{ tile: [26, 10], stand: [26, 12], free: 6, roadLen: 6, linkTo: hq }];
  const game = podGame({ flags: [hq], open });
  // The first look at the HQ flag picks its neighbour, as from a stand behind a wall.
  const screen = game.screen;
  let looks = 0;
  game.screen = tile => same(tile, hq) && looks++ === 0 ? { x: 210, y: 100 } : screen(tile);
  const result = await placeFlag({ session, near: [26, 10], create: true, connectTo: hq }, game);
  assert.equal(result.reason, undefined);
  assert.deepEqual([result.flag, result.connectedTo, result.roadLen], [[26, 10], hq, 6]);
  assert.ok(game.log.includes(`walk ${turnAbout(hq, [20, 12], 3)} within 2`), "walked round to the far side");
  assert.equal(game.clicks.filter(c => c.tool === "road" && same(c.hover, [21, 10])).length, 0, "never clicked the wrong tile");
  assert.equal(game.roads.length, 1);
});
