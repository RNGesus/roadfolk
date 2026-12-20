// Shared pieces of the first-person helpers (place.mjs, place-flag.mjs): the browser runner,
// one call's time budget and waits, aiming, and road maths on the ?agent snapshot. Input only:
// keys, mouse and walking; never game-state writes.
import { setTimeout as delay } from "node:timers/promises";
import { gameState, readState } from "./game-state.mjs";
import { batch, walkTo } from "./walk-to.mjs";

export function browser(session, signal) {
  return {
    read: timeout => gameState({ session, timeout }),
    // `fullState()`: the next frame's snapshot with `roads.paths`.
    full: timeout => gameState({ session, full: true, timeout }),
    screen: (tile, timeout) => gameState({ session, screen: tile.join(), timeout }),
    input: (commands, timeout) => batch(session, commands, timeout),
    walk: (target, face, timeout, within = 0) => walkTo({ session, target: target.join(), face, run: true, within, timeout, signal }),
    // `window.roadfolk.focus` (numbers only reach the page). False if this build has none.
    focus: (spec, timeout = 2000) => readState(session, timeout,
      `typeof window.roadfolk?.focus === "function" ? (window.roadfolk.focus(${JSON.stringify(spec)}), true) : false`),
  };
}

export const same = (a, b) => a?.[0] === b?.[0] && a?.[1] === b?.[1];
export const move = ({ x, y }) => ["mouse", "move", String(x), String(y)];
export const click = [["mouse", "down", "left"], ["mouse", "up", "left"]];
export const key = tile => tile.join();

// Space toggles pause; the walk, hover and snapshots keep working while paused. Put back the
// caller's state however the call ended (including an interrupt), without the call's budget.
// Returns an error message, or nothing once play has resumed.
export async function resume(runner) {
  try {
    let state = await runner.read(1000);
    if (!state.paused) return;
    await runner.input([["press", "Space"]], 1000);
    const until = performance.now() + 2500;
    do {
      await delay(100);
      state = await runner.read(1000);
      if (!state.paused) return;
    } while (performance.now() < until);
    return "game still paused";
  } catch (error) { return error.message; }
}

/**
 * One call's clock and its waits on the snapshot. `limit` ms in all; `extend` adds time for a
 * later phase (a road split, say). `state` is the latest snapshot read.
 */
export function controller(runner, { limit, signal, timeout = "Call timed out" }) {
  let deadline = performance.now() + limit;
  const ctx = {
    runner, state: null, signal,
    extend(ms) { deadline = Math.max(deadline, performance.now() + ms); },
    budget(max = 2000) {
      signal?.throwIfAborted();
      const ms = Math.ceil(deadline - performance.now());
      if (ms <= 0) throw new Error(timeout);
      return Math.min(ms, max);
    },
    async wait(description, check) {
      const until = performance.now() + ctx.budget();
      let state;
      do {
        state = ctx.state = await runner.read(ctx.budget());
        if (state.mode !== "walk") throw new Error("Expected first person. Open Roadfolk with ?walk&agent.");
        if (check(state)) return state;
        await delay(100);
      } while (performance.now() < until);
      throw new Error(`Timed out waiting for ${description} (tool=${state.tool}, hover=${state.hover}, ${state.hoverReason ?? state.panel})`);
    },
    // Walk to `stand`, face `tile`, put the mouse on it and wait for that exact hover with `tool`.
    async aim({ tile, stand }, tool) {
      if (stand) await runner.walk(stand, false, ctx.budget(20000));
      await runner.walk(tile, true, ctx.budget(5000));
      const point = await runner.screen(tile, ctx.budget());
      if (!point) throw new Error(`${tool} target ${tile} off screen from ${stand}`);
      await runner.input([move(point)], ctx.budget());
      await ctx.wait(`${tool} hover at ${tile}`, s => s.tool === tool && same(s.hover, tile));
      if (!ctx.state.hoverLegal) throw new Error(`Illegal ${tool} at ${tile}: ${ctx.state.hoverReason}`);
    },
    // Point the snapshot's site lists at `near` and its road lengths at `to` (both tiles), and wait
    // for a snapshot that shows it and passes `check`. False when this build has no focus.
    async focus(spec, description, check = () => true) {
      const page = spec && { near: spec.near, to: spec.to ?? [] };
      if (!runner.focus || !await runner.focus(page ?? null, ctx.budget())) return false;
      const shown = s => page ? JSON.stringify(s.focus) === JSON.stringify(page) : s.focus === undefined;
      await ctx.wait(description, s => shown(s) && check(s));
      return true;
    },
  };
  return ctx;
}

// walk/ground.rs: odd rows are half a step east, rows grow south. sim::Map::dist in steps.
export function hexDistance(a, b) {
  const axial = ([col, row]) => [col - (row - (row & 1)) / 2, row];
  const [aq, ar] = axial(a), [bq, br] = axial(b);
  const dq = aq - bq, dr = ar - br;
  return (Math.abs(dq) + Math.abs(dr) + Math.abs(dq + dr)) / 2;
}

// `from` turned about `centre` by `sixths` × 60° on the hex grid: 3 gives the far side.
export function turnAbout(centre, from, sixths) {
  const cube = ([col, row]) => { const x = col - (row - (row & 1)) / 2; return [x, -x - row, row]; };
  const c = cube(centre);
  let d = cube(from).map((v, i) => v - c[i]);
  for (let i = 0; i < ((sixths % 6) + 6) % 6; i++) d = [-d[2], -d[0], -d[1]];
  const [x, , z] = d.map((v, i) => v + c[i]);
  return [x + (z - (z & 1)) / 2, z];
}

/**
 * Compare tiles `a` and `b` by ground distance from `near` (odd rows half a step east), to a
 * thousandth of a step, then row, then column: hex grids have many exact ties, and this breaks
 * them as `ground_key` in crates/sim/src/pods.rs does.
 */
export function nearer(near) {
  const ground = ([col, row]) => Math.round(Math.hypot(col + (row % 2) / 2 - near[0] - (near[1] % 2) / 2,
    (row - near[1]) * Math.sqrt(3) / 2) * 1000);
  return (a, b) => ground(a) - ground(b) || a[1] - b[1] || a[0] - b[0];
}

/** Default southeast flag. Dig sites report their ruin’s gate explicitly. */
export const gateOf = ([col, row]) => [col + (row % 2), row + 1];

/**
 * What `--pod N` means on the snapshot's `podPlan` (the hub picker, `sim::pods::plan`): where to
 * list sites (`near`), which flag to link to (`connectTo`), `spread` for Farms and the planned
 * tile to take first when it is listed (`prefer`). `kind` is `"hub"` for the hub flag (its trunk
 * goes to the HQ flag), or Bakery, Mill or Well round the hub, or Farm round the Mill's flag: the
 * first planned Farm tile without a Farm in `buildings` (pods have 2–5 Farms). Throws when the
 * plan is missing, not ready, doesn't fit or has no such pod, and for Farms when the pod's Mill
 * isn't where planned or all its planned Farms are placed.
 */
export function podStep(plan, pod, kind, buildings = []) {
  if (!plan) throw new Error("No podPlan in the snapshot: open the game with ?agent on a current build");
  if (!plan.ready) throw new Error("podPlan is not ready yet: wait for state.podPlan.ready");
  if (!plan.fits) throw new Error(`podPlan doesn't fit this map: ${plan.reason ?? "no reason given"}`);
  const p = plan.pods?.[pod - 1];
  if (!p) throw new Error(`No pod ${pod} in podPlan (pods 1 and 2)`);
  if (kind === "hub") return { near: p.hub, connectTo: plan.hq, prefer: p.hub };
  if (kind === "Farm") {
    if (!buildings.some(b => b.kind === "Mill" && same(b.tile, p.mill))) {
      throw new Error(`Pod ${pod}'s Mill isn't at its planned tile ${p.mill}: place its Farms with --near, --connect-to and --spread 4 on that Mill's flag`);
    }
    const prefer = p.farms.find(f => !buildings.some(b => b.kind === "Farm" && same(b.tile, f)));
    if (!prefer) throw new Error(`Pod ${pod}'s ${p.farms.length} planned Farms are all placed: podPlan has no more Farms for it`);
    return { near: p.millFlag, connectTo: p.millFlag, spread: 4, prefer };
  }
  const prefer = { Bakery: p.bakery, Mill: p.mill, Well: p.well }[kind];
  if (!prefer) throw new Error(`--pod places Bakery, Mill, Well or Farm, not ${kind}`);
  return { near: p.hub, connectTo: p.hub, prefer };
}

/**
 * Where to put flags on a road of `len` steps so its segments are 2–3 steps, when `legal(i)` says
 * whether the tile `i` steps from the start takes a flag. Shortest longest segment first, then
 * the most segments (more 2-step ones carry more). Returns step counts from the start, in order;
 * empty when the road needs no split. Same plan as `split_points` in crates/sim/src/pods.rs.
 */
export function planSplits(len, legal) {
  for (let longest = 3; longest <= Math.max(len, 3); longest++) {
    // best[i]: [segments, previous cut] for the best way to reach step i with a flag there.
    const best = new Array(len + 1).fill(null);
    best[0] = [0, 0];
    for (let i = 2; i <= len; i++) {
      if (i < len && !legal(i)) continue;
      for (let s = 2; s <= Math.min(longest, i); s++) {
        const from = best[i - s];
        if (from && (!best[i] || from[0] + 1 > best[i][0])) best[i] = [from[0] + 1, i - s];
      }
    }
    if (best[len]) {
      const points = [];
      for (let at = best[len][1]; at > 0; at = best[at][1]) points.push(at);
      return points.reverse();
    }
  }
  return [];
}

/** The tiles of the road joining flags `a` and `b` in `paths` (`fullState().roads.paths`), from `a`. */
export function roadPath(paths, a, b) {
  for (const { ends, path } of paths ?? []) {
    if (same(ends[0], a) && same(ends[1], b)) return path;
    if (same(ends[0], b) && same(ends[1], a)) return path.toReversed();
  }
  return null;
}

/**
 * The flags from `a` to `b` along a road already split (each flag between them joins exactly two
 * roads), from `fullState().roads.paths`: `[a, ..., b]`, or null when no such chain joins them.
 */
export function roadChain(paths, a, b) {
  const roads = new Map();
  for (const { ends } of paths ?? []) {
    for (const [x, y] of [ends, ends.toReversed()]) {
      if (!roads.has(key(x))) roads.set(key(x), []);
      roads.get(key(x)).push(y);
    }
  }
  for (const first of roads.get(key(a)) ?? []) {
    const chain = [a];
    let at = first;
    for (;;) {
      chain.push(at);
      if (same(at, b)) return chain;
      const next = (roads.get(key(at)) ?? []).filter(t => !same(t, chain.at(-2)));
      if (next.length !== 1 || chain.some(t => same(t, next[0]))) break;
      at = next[0];
    }
  }
  return null;
}

/**
 * Flags whose way to the HQ passes `flag` (including it), from `fullState()`: the branch a new
 * building can join when `flag` itself has no room. Roads cost their steps, like the carriers'
 * routes when no goods wait. Bakery flags are left out, so a Bakery stays a leaf.
 */
export function branchFlags(state, flag) {
  const hq = state.buildings.find(b => b.kind === "Headquarters");
  if (!hq) return [];
  const bakeries = new Set(state.buildings.filter(b => b.kind === "Bakery").map(b => key(gateOf(b.tile))));
  const roads = new Map();
  for (const { ends, path } of state.roads?.paths ?? []) {
    for (const [a, b] of [ends, ends.toReversed()]) {
      if (!roads.has(key(a))) roads.set(key(a), []);
      roads.get(key(a)).push([key(b), path.length - 1]);
    }
  }
  // Dijkstra from the HQ flag; `parent` points one flag closer to the HQ.
  const start = key(gateOf(hq.tile));
  const dist = new Map([[start, 0]]), parent = new Map(), done = new Set();
  for (;;) {
    let next = null;
    for (const [tile, d] of dist) if (!done.has(tile) && (next === null || d < dist.get(next))) next = tile;
    if (next === null) break;
    done.add(next);
    for (const [other, steps] of roads.get(next) ?? []) {
      const d = dist.get(next) + steps;
      if (!dist.has(other) || d < dist.get(other)) { dist.set(other, d); parent.set(other, next); }
    }
  }
  const target = key(flag);
  return [...dist.keys()].filter(tile => {
    if (bakeries.has(tile)) return false;
    for (let at = tile; at !== undefined; at = parent.get(at)) if (at === target) return true;
    return false;
  }).map(tile => tile.split(",").map(Number));
}
