// place.mjs pausing, place-flag.mjs and map-shot.mjs against small fake games: no browser.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { place } from "./place.mjs";
import { placeFlag, placeFlagArgs, rankFlagSites } from "./place-flag.mjs";
import { cropBox, frameTiles, mapShot, mapShotArgs, settlement } from "./map-shot.mjs";
import { walkTo } from "./walk-to.mjs";

const session = "scout";
const same = (a, b) => a?.[0] === b?.[0] && a?.[1] === b?.[1];

// A walk-mode game that answers the real keys: Space pauses, 1 selects flags, Escape drops a
// tool, b opens the palette. The mouse hovers tile (x/10, y/10); a left press places.
function fakeGame({ paused = false, flagSites = [], buildSites = [], congestion = [], legal = () => true, split = true, onWalk } = {}) {
  const g = {
    mode: "walk", paused, panel: "none", tool: "inspect", hover: null, hoverLegal: false,
    roads: { segments: 4, flags: 5, disconnected: 0, start: null }, congestion,
    buildings: [{ kind: "Headquarters", tile: [5, 5], status: "active" }], player: { tile: [0, 0] },
  };
  const log = [], clicks = [];
  let mouse = null;
  const sites = () => g.tool === "flag" ? flagSites : g.tool === "Well" ? buildSites : undefined;
  function refresh() {
    g.hover = mouse && g.panel === "none" ? [mouse.x / 10, mouse.y / 10] : null;
    const listed = sites()?.some(s => same(s.tile, g.hover));
    g.hoverLegal = !!g.hover && !!listed && legal(g.hover);
    if (g.hover && !g.hoverLegal) g.hoverReason = "can't place flag"; else delete g.hoverReason;
  }
  return {
    g, log, clicks,
    read: () => structuredClone({ ...g, sites: sites(), buildTargets: g.panel === "palette" ? { Well: { x: 2000, y: 2000 } } : undefined }),
    input(commands) {
      for (const command of commands) {
        log.push(command.join(" "));
        const [kind, action, x, y] = command;
        if (kind === "press") {
          if (action === "Space") g.paused = !g.paused;
          if (action === "1") Object.assign(g, { tool: "flag", panel: "none" });
          if (action === "2") Object.assign(g, { tool: "road", panel: "none" });
          if (action === "b") g.panel = g.panel === "palette" ? "none" : "palette";
          if (action === "Escape") g.tool = "inspect";
        } else if (kind === "mouse" && action === "move") {
          mouse = { x: Number(x), y: Number(y) };
        } else if (kind === "mouse" && action === "down" && x === "left") {
          clicks.push({ hover: g.hover, paused: g.paused, tool: g.tool });
          if (g.panel === "palette" && mouse?.x === 2000) Object.assign(g, { tool: "Well", panel: "none" });
          else if (g.hoverLegal && g.tool === "flag") {
            g.roads.flags++;
            if (split) g.roads.segments++;
            flagSites = flagSites.filter(s => !same(s.tile, g.hover));
          } else if (g.hoverLegal && g.tool === "Well") {
            g.buildings.push({ kind: "Well", tile: g.hover, status: "planned", progress: 0 });
            buildSites = buildSites.filter(s => !same(s.tile, g.hover));
          }
        }
        refresh();
      }
    },
    screen: tile => ({ x: tile[0] * 10, y: tile[1] * 10 }),
    walk(target, face, timeout, within = 0) {
      log.push(`walk ${target} ${face ? "face" : `within ${within}`}`);
      onWalk?.(g, target, face, { set flagSites(list) { flagSites = list; } });
      refresh();
    },
  };
}
const presses = (log, key) => log.filter(line => line === `press ${key}`).length;
const site = (col, row, road = [[0, 9], [9, 9]]) => ({ tile: [col, row], stand: [col, row + 2], road });

test("place pauses a running game for the call and resumes it, unless told not to", async () => {
  const well = { tile: [7, 3], stand: [7, 5] };
  const running = fakeGame({ buildSites: [well] });
  const result = await place({ session, kind: "Well", connect: false }, running);
  assert.equal(result.reason, undefined);
  assert.equal(result.pausedForCall, true);
  assert.deepEqual(result.site, well.tile);
  assert.ok(running.clicks.every(c => c.paused), "every click lands while paused");
  assert.equal(presses(running.log, "Space"), 2);
  assert.equal(running.g.paused, false);

  const held = fakeGame({ paused: true, buildSites: [well] });
  const kept = await place({ session, kind: "Well", connect: false }, held);
  assert.equal(kept.pausedForCall, undefined);
  assert.equal(presses(held.log, "Space"), 0);
  assert.equal(held.g.paused, true);

  const live = fakeGame({ buildSites: [well] });
  await place({ session, kind: "Well", connect: false, pause: false }, live);
  assert.equal(presses(live.log, "Space"), 0);
  assert.ok(live.clicks.every(c => !c.paused));
});

test("place restores play after a failure and after an interrupt", async () => {
  const empty = fakeGame();
  const failed = await place({ session, kind: "Well", connect: false }, empty);
  assert.match(failed.reason, /No reachable Well site/);
  assert.equal(empty.g.paused, false);

  const controller = new AbortController();
  const interrupted = fakeGame({ buildSites: [{ tile: [7, 3], stand: [7, 5] }],
    onWalk: () => controller.abort(new Error("Interrupted by SIGINT")) });
  const result = await place({ session, kind: "Well", connect: false, signal: controller.signal }, interrupted);
  assert.match(result.reason, /Interrupted by SIGINT/);
  assert.equal(interrupted.g.paused, false);
  assert.equal(interrupted.clicks.filter(c => c.tool === "Well").length, 0);
});

test("place-flag parses a tile or --busiest and reports usage as one JSON error", () => {
  assert.deepEqual(placeFlagArgs(["--session", session, "34,38"]), { session, near: [34, 38], busiest: false, pause: true });
  assert.deepEqual(placeFlagArgs(["--session", session, "--busiest", "--no-pause"]), { session, near: null, busiest: true, pause: false });
  assert.deepEqual(placeFlagArgs(["--session", session]), { session, near: null, busiest: false, pause: true });
  for (const args of [["34,38"], ["--session", session, "34,38", "--busiest"], ["--session", session, "34;38"],
    ["--session", session, "1,2", "3,4"]]) {
    assert.throws(() => placeFlagArgs(args), /Usage/);
  }
  const child = spawnSync(process.execPath, [fileURLToPath(new URL("place-flag.mjs", import.meta.url)), "--busiest"],
    { encoding: "utf8", timeout: 5000 });
  assert.equal(child.status, 1);
  assert.match(JSON.parse(child.stdout).reason, /Usage/);
  assert.equal(child.stderr, "");
});

test("--busiest prefers the longest road at the busiest flag, from its middle outwards", () => {
  const busy = { tile: [10, 10], goods: 8, waiting: 3 };
  const long = [[10, 10], [10, 20]], short = [[10, 10], [14, 10]], other = [[0, 0], [0, 9]];
  const sites = [site(10, 12, long), site(10, 14, long), site(10, 16, long), site(10, 18, long),
    site(12, 10, short), site(0, 4, other)];
  const ranked = rankFlagSites(sites, { busy }).map(s => s.tile.join());
  assert.deepEqual(ranked, ["10,14", "10,16", "10,12", "10,18", "12,10"]);
  assert.deepEqual(rankFlagSites(sites, { near: [0, 5] })[0].tile, [0, 4]);
  assert.equal(rankFlagSites(sites), sites);
});

test("place-flag walks, faces, verifies the hover and the split, then drops the tool and resumes", async () => {
  const game = fakeGame({ flagSites: [site(3, 3), site(30, 34), site(31, 35)] });
  const result = await placeFlag({ session, near: [30, 33] }, game);
  assert.equal(result.reason, undefined);
  assert.deepEqual(result.site, [30, 34]);
  assert.deepEqual(result.stand, [30, 36]);
  assert.deepEqual([result.flags, result.segments], [6, 5]);
  assert.equal(result.pausedForCall, true);
  assert.deepEqual(game.log.filter(l => l.startsWith("walk")), ["walk 30,36 within 0", "walk 30,34 face"]);
  assert.deepEqual(game.clicks, [{ hover: [30, 34], paused: true, tool: "flag" }]);
  assert.equal(game.g.tool, "inspect");
  assert.equal(game.g.paused, false);
});

test("place-flag retries a different tile after a missed hover or a stale site, at most three", async () => {
  const game = fakeGame({ flagSites: [site(30, 34), site(30, 30), site(20, 20), site(10, 10)], legal: tile => tile[1] < 25 });
  const result = await placeFlag({ session, near: [30, 33] }, game);
  assert.deepEqual(result.retries.map(r => r.tile), [[30, 34], [30, 30]]);
  assert.match(result.retries[0].reason, /Illegal flag at 30,34/);
  assert.deepEqual(result.site, [20, 20]);
  assert.equal(result.reason, undefined);

  const stale = fakeGame({ flagSites: [site(30, 34), site(30, 30), site(20, 20)], legal: () => false });
  const failed = await placeFlag({ session }, stale);
  assert.match(failed.reason, /Illegal flag at 20,20/);
  assert.equal(failed.retries.length, 2);
  assert.equal(stale.clicks.length, 0);
  assert.equal(stale.g.paused, false);
});

test("place-flag never clicks twice when a click did not split a road", async () => {
  const game = fakeGame({ flagSites: [site(30, 34), site(30, 30)], split: false });
  const result = await placeFlag({ session }, game);
  assert.match(result.reason, /did not split a road/);
  assert.equal(game.clicks.length, 1);
  assert.equal(result.retries, undefined);
});

test("place-flag --busiest needs congestion and walks towards the busy flag for sites", async () => {
  const calm = fakeGame({ flagSites: [site(3, 3)] });
  const none = await placeFlag({ session, busiest: true }, calm);
  assert.match(none.reason, /No congested flag/);
  assert.equal(presses(calm.log, "1"), 0);
  assert.equal(calm.g.paused, false);

  const busy = { tile: [40, 40], goods: 8, waiting: 2 };
  const far = fakeGame({ congestion: [busy], flagSites: [site(3, 3)], onWalk(g, target, face, sites) {
    if (same(target, busy.tile)) sites.flagSites = [site(40, 42, [[40, 40], [40, 46]]), site(40, 44, [[40, 40], [40, 46]])];
  } });
  const result = await placeFlag({ session, busiest: true }, far);
  assert.equal(result.reason, undefined);
  assert.deepEqual(result.busiest, busy);
  assert.deepEqual(result.road, [[40, 40], [40, 46]]);
  assert.equal(far.log.find(l => l.startsWith("walk")), "walk 40,40 within 3");
});

test("map-shot arguments, framing and crop helpers", () => {
  assert.deepEqual(mapShotArgs(["--session", session, "--out", "a/b.png"]),
    { session, out: "a/b.png", around: null, radius: undefined, width: 1000 });
  assert.deepEqual(mapShotArgs(["--session", session, "--out", "m.png", "--around", "33,32", "--radius", "6"]),
    { session, out: "m.png", around: [33, 32], radius: 6, width: 1000 });
  for (const args of [["--out", "m.png"], ["--session", session], ["--session", session, "--out", "m.jpg"],
    ["--session", session, "--out", "m.png", "--radius", "6"], ["--session", session, "--out", "m.png", "--around", "1;2"]]) {
    assert.throws(() => mapShotArgs(args), /Usage/);
  }
  assert.deepEqual(settlement([{ tile: [32, 32] }, { tile: [36, 28] }, { tile: [30, 35] }]), { centre: [33, 32], radius: 6 });
  assert.throws(() => settlement([]), /--around/);
  assert.equal(frameTiles([1, 1], 3).length, 9);
  assert.ok(frameTiles([1, 1], 3).every(([c, r]) => c >= 0 && r >= 0));
  const view = { w: 1280, h: 720 };
  assert.deepEqual(cropBox([{ x: 100, y: 100 }, null, { x: 300, y: 250 }], view), { x: 60, y: 60, w: 280, h: 230 });
  assert.deepEqual(cropBox([{ x: 10, y: 700 }], view), { x: 0, y: 660, w: 50, h: 60 });
  assert.deepEqual(cropBox([], view), { x: 0, y: 0, w: 1280, h: 720 });
});

// A map view that pans with right drags and zooms with the wheel (scroll down zooms out), and a
// walk that F re-enters south of where the map looked, as Walk::enter does.
function fakeMap({ flipWheel = false } = {}) {
  const view = { w: 1280, h: 720 };
  const walkPose = { tile: [33, 32], facing: [33, 29], heading: 1.2, pitch: -0.15 };
  const g = { mode: "walk", panel: "none", player: { ...walkPose }, camera: null,
    buildings: [{ kind: "Headquarters", tile: [32, 32] }, { kind: "Farm", tile: [36, 28] }] };
  const log = [], shots = [];
  let mouse = { x: 0, y: 0 }, drag = null;
  const project = ([col, row]) => {
    const x = (col * 20 - g.camera.x) * g.camera.zoom + view.w / 2;
    const y = (row * 16 - g.camera.y) * g.camera.zoom + view.h / 2;
    return x >= 0 && y >= 0 && x < view.w && y < view.h ? { x, y } : null;
  };
  return {
    g, log, shots,
    read: () => structuredClone(g),
    screen: tile => g.mode === "map" ? project(tile) : null,
    viewport: () => view,
    input(commands) {
      for (const [kind, action, a, b] of commands) {
        log.push([kind, action, a, b].filter(v => v !== undefined).join(" "));
        if (kind === "press" && action === "f") {
          if (g.mode === "walk") {
            g.mode = "map";
            g.camera = { x: 33 * 20, y: 34 * 16, zoom: 1 };
            delete g.player;
          } else {
            g.mode = "walk";
            g.player = { tile: [33, 35], facing: [33, 33], heading: Math.PI / 2, pitch: -0.04 };
            g.camera = null;
          }
        } else if (kind === "mouse" && action === "move") {
          mouse = { x: Number(a), y: Number(b) };
          if (drag) {
            g.camera.x = drag.cam.x - (mouse.x - drag.from.x) / g.camera.zoom;
            g.camera.y = drag.cam.y - (mouse.y - drag.from.y) / g.camera.zoom;
          }
        } else if (kind === "mouse" && action === "down" && a === "right") {
          drag = { from: mouse, cam: { ...g.camera } };
        } else if (kind === "mouse" && action === "up" && a === "right") {
          drag = null;
        } else if (kind === "mouse" && action === "wheel") {
          const out = (Number(a) > 0) !== flipWheel;
          g.camera.zoom = Math.min(3.5, Math.max(0.5, g.camera.zoom * (out ? 1 / 1.15 : 1.15)));
        } else if (kind === "mouse" && action === "down" && a === "left") {
          throw new Error("map-shot must never left-click");
        }
      }
    },
    shoot(rect, out, width) {
      shots.push({ rect, out, width, mode: g.mode });
      return `${Math.min(width, rect.w)}x${rect.h}`;
    },
    walk(options) {
      log.push(`walk ${options.target}${options.face ? ` face ${options.heading} ${options.pitch}` : ""}`);
      if (options.face) Object.assign(g.player, { heading: options.heading, pitch: options.pitch, facing: walkPose.facing });
      else g.player.tile = options.target.split(",").map(Number);
    },
  };
}

test("map-shot frames the settlement with drags and wheel notches, then restores the walk pose", async () => {
  for (const flipWheel of [false, true]) {
    const game = fakeMap({ flipWheel });
    const result = await mapShot({ session, out: "target/steer/map.png", width: 1000 }, game);
    assert.equal(result.reason, undefined, result.reason);
    assert.deepEqual([result.around, result.radius], [[34, 30], 4]);
    assert.equal(game.shots.length, 1);
    assert.equal(game.shots[0].mode, "map");
    const { rect } = game.shots[0];
    assert.ok(rect.w > 1280 * 0.45 || rect.h > 720 * 0.45, JSON.stringify(rect));
    assert.ok(rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= 1280 && rect.y + rect.h <= 720);
    assert.equal(presses(game.log, "f"), 2);
    assert.equal(game.g.mode, "walk");
    assert.equal(result.pose.restoredBy, "walk-to");
    assert.deepEqual(result.pose.afterF.tile, [33, 35]);
    assert.deepEqual(result.pose.final, result.pose.recorded);
    assert.equal(result.pose.matched, true);
    assert.equal(result.pose.facingMatched, true);
    assert.deepEqual(game.log.filter(l => l.startsWith("walk")), ["walk 33,32", "walk 33,32 face 1.2 -0.15"]);
  }
});

test("map-shot outside first person fails without pressing F", async () => {
  const game = fakeMap();
  game.g.mode = "map";
  const result = await mapShot({ session, out: "m.png" }, game);
  assert.match(result.reason, /first person/);
  assert.equal(presses(game.log, "f"), 0);
});

test("walk can turn to an exact recorded heading and pitch instead of a tile", async () => {
  let ms = 0;
  const poses = [{ heading: 0.2, pitch: 0.3 }, { heading: 0.2, pitch: -0.4 }, { heading: 1.15, pitch: -0.4 }];
  const pressed = [];
  const runner = {
    now: () => ms,
    read: () => ({ mode: "walk", grid: [[0]], player: { x: 0, y: 0, tile: [0, 0], ...(poses.length > 1 ? poses.shift() : poses[0]) } }),
    press(keys, duration) { pressed.push(keys.join("+")); ms += duration + 330; },
  };
  const player = await walkTo({ session, target: "0,0", face: true, heading: 1.2, pitch: -0.4 }, runner);
  assert.equal(player.heading, 1.15);
  assert.deepEqual(pressed, ["ArrowDown", "ArrowLeft"]);
  await assert.rejects(walkTo({ session, target: "0,0", heading: 1 }, runner), /Usage/);
});
