// Node 22+. Steer the existing walk by ordinary keyboard input, never by writing game state.
import { execFileSync } from "node:child_process";
import { setImmediate as yieldTurn } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { readState } from "./game-state.mjs";

// walk/ground.blood: odd rows are half a step east, and rows grow south.
const STEP = 18;
const PITCH = -0.15;
const TOLERANCE = 0.08;
const SAMPLE_MS = 330; // allow a new 4 Hz snapshot after keyup, including while paused
const STALL_MS = 4000;
// After this long without progress, back off once (S) and replan before giving up.
const BACKOFF_MS = 2000;
// Longest press: replan often, but less often along a straight run of 3 or more steps.
const PRESS_MS = 1200;
const RUN_PRESS_MS = 2400;
// Without --timeout: 30 s, or this much per step of the first route plus 10 s if longer.
const TIMEOUT_MS = 30000;
const STEP_MS = 2000;
// Axial offsets in sim::Map::neighbor order: E, SE, SW, W, NW, NE (rows grow south).
const AXIAL = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]];
// Walk graph bits 6–11: the diagonal 30° between directions d and d+1, two steps out.
const DIAGONAL = AXIAL.map(([aq, ar], d) => [aq + AXIAL[(d + 1) % 6][0], ar + AXIAL[(d + 1) % 6][1]]);

export function coordinates([col, row]) {
  return { x: (col + (row % 2) / 2) * STEP, y: -row * STEP * Math.sqrt(3) / 2 };
}

const axial = ([col, row]) => [col - (row - (row & 1)) / 2, row];

// Steps between two tiles, as sim.Map.dist counts them.
export function hexDistance(a, b) {
  const [q0, r0] = axial(a), [q1, r1] = axial(b);
  const dq = q0 - q1, dr = r0 - r1;
  return (Math.abs(dq) + Math.abs(dr) + Math.abs(dq + dr)) / 2;
}

const offset = ([q, r]) => [q + (r - (r & 1)) / 2, r];
const edge = (grid, tile, d) => !!(grid[tile[1]]?.[tile[0]] & (1 << d));
const step = (tile, [dq, dr], times = 1) => {
  const [q, r] = axial(tile);
  return offset([q + dq * times, r + dr * times]);
};

/**
 * Whether the walk can go in a straight line from tile `from` to tile `to` on the graph: along a
 * hex direction, or 30° between two neighbouring directions d and d+1, where the line crosses no
 * tile centre and runs from A along the border between A+d and A+(d+1) to the tile beyond both.
 * Every edge on the way must be open: a diagonal is bit 6+d, which the game samples along the
 * line itself, so it may pass between two trunks. Returns the number of edges (a diagonal counts
 * as one), or 0 when there's no such line.
 */
export function straightRun(grid, from, to) {
  const [q0, r0] = axial(from), [q1, r1] = axial(to);
  const dq = q1 - q0, dr = r1 - r0;
  for (let d = 0; d < 6; d++) {
    const [aq, ar] = AXIAL[d], [bq, br] = AXIAL[(d + 1) % 6];
    // Along direction d: m steps of (aq, ar).
    const m = aq ? dq / aq : dr / ar;
    if (Number.isInteger(m) && m > 0 && aq * m === dq && ar * m === dr) {
      for (let i = 0; i < m; i++) if (!edge(grid, step(from, AXIAL[d], i), d)) return 0;
      return m;
    }
    // Between d and d+1: n diagonals of (aq + bq, ar + br).
    const [cq, cr] = [aq + bq, ar + br];
    const n = cq ? dq / cq : dr / cr;
    if (Number.isInteger(n) && n > 0 && cq * n === dq && cr * n === dr) {
      for (let i = 0; i < n; i++) if (!edge(grid, step(from, [cq, cr], i), 6 + d)) return 0;
      return n;
    }
  }
  return 0;
}

export function parseTile(value) {
  if (typeof value !== "string" || !/^\d+,\d+$/.test(value)) return null;
  const tile = value.split(",").map(Number);
  return tile.every(Number.isSafeInteger) ? tile : null;
}

// Edge lengths in thousandths of a step: a neighbour, then a diagonal (√3 steps).
const LENGTH = [1000, 1732];

// Shortest route on the sampled collision graph. The bits follow sim::Map::neighbor, then the
// diagonals. Ties go to the tile found first, so a graph without diagonals is searched breadth
// first. Prefer the actual goal; if blocked (e.g. HQ), accept a reachable centre within range.
export function findPath(grid, start, target, within = 0) {
  if (!grid?.length) throw new Error("Missing walk grid. Rebuild and open ?walk&agent.");
  const width = grid[0].length;
  const index = ([x, y]) => y * width + x;
  const parent = new Int32Array(width * grid.length).fill(-1);
  const cost = new Float64Array(width * grid.length).fill(Infinity);
  const done = new Uint8Array(width * grid.length);
  const queue = new Queue();
  parent[index(start)] = index(start);
  cost[index(start)] = 0;
  queue.push(0, start);
  const goal = coordinates(target);
  let end;
  for (let tile; (tile = queue.pop());) {
    const [x, y] = tile;
    if (done[index(tile)]) continue;
    done[index(tile)] = 1;
    if (x === target[0] && y === target[1]) { end = tile; break; }
    if (!end && within > 0) {
      const p = coordinates(tile);
      if (Math.hypot(p.x - goal.x, p.y - goal.y) <= within * STEP + 1e-6) end = tile;
    }
    for (let d = 0; d < 12; d++) {
      if (!(grid[y][x] & (1 << d))) continue;
      const next = step(tile, d < 6 ? AXIAL[d] : DIAGONAL[d - 6]), id = index(next);
      const total = cost[index(tile)] + LENGTH[d < 6 ? 0 : 1];
      if (done[id] || total >= cost[id]) continue;
      cost[id] = total;
      parent[id] = index(tile);
      queue.push(total, next);
    }
  }
  if (!end) throw new Error(`No walkable path from ${start} to ${target} within ${within} steps`);
  const path = [];
  for (let i = index(end); i !== index(start); i = parent[i]) path.push([i % width, Math.floor(i / width)]);
  return path.reverse();
}

// A binary heap of [cost, order, tile]: cheapest first, then first pushed.
class Queue {
  #heap = [];
  #pushed = 0;
  #less = (a, b) => a[0] < b[0] || (a[0] === b[0] && a[1] < b[1]);
  push(cost, tile) {
    const heap = this.#heap;
    heap.push([cost, this.#pushed++, tile]);
    for (let i = heap.length - 1; i > 0;) {
      const up = (i - 1) >> 1;
      if (!this.#less(heap[i], heap[up])) break;
      [heap[i], heap[up]] = [heap[up], heap[i]];
      i = up;
    }
  }
  pop() {
    const heap = this.#heap;
    if (!heap.length) return undefined;
    const top = heap[0], last = heap.pop();
    if (heap.length) {
      heap[0] = last;
      for (let i = 0; ;) {
        const l = 2 * i + 1, r = l + 1;
        let min = i;
        if (l < heap.length && this.#less(heap[l], heap[min])) min = l;
        if (r < heap.length && this.#less(heap[r], heap[min])) min = r;
        if (min === i) break;
        [heap[i], heap[min]] = [heap[min], heap[i]];
        i = min;
      }
    }
    return top[2];
  }
}

// Length of a route of tiles in walk units.
function routeLength(tiles) {
  let length = 0;
  for (let i = 1; i < tiles.length; i++) {
    const a = coordinates(tiles[i - 1]), b = coordinates(tiles[i]);
    length += Math.hypot(a.x - b.x, a.y - b.y);
  }
  return length;
}

export function batch(session, commands, timeout) {
  execFileSync("agent-browser", ["--session", session, "batch", "--bail"], {
    input: JSON.stringify(commands), timeout, stdio: ["pipe", "ignore", "pipe"],
  });
}

// CLI only. Let an in-flight batch finish its keyups before cancelling the next step.
export function interruptSignal() {
  const controller = new AbortController();
  for (const name of ["SIGINT", "SIGTERM"]) {
    process.once(name, () => controller.abort(new Error(`Interrupted by ${name}`)));
  }
  return controller.signal;
}

function browser(session) {
  return {
    now: () => performance.now(),
    read: async timeout => {
      await yieldTurn(); // deliver interrupts queued during synchronous browser commands
      return readState(session, Math.min(2000, timeout),
        "({ ...window.roadfolk?.state(), grid: window.roadfolk?.walkGrid() })");
    },
    press(keys, ms, timeout) {
      const up = keys.toReversed().map(key => ["keyup", key]);
      try {
        batch(session, [...keys.map(key => ["keydown", key]), ["wait", String(ms)], ...up,
          ["wait", String(SAMPLE_MS)]], Math.min(timeout, ms + 2000));
      } catch (error) {
        // A failed batch may have stopped between keydown and keyup.
        for (const command of up) {
          try { batch(session, [command], 1000); } catch { /* report the original error */ }
        }
        throw error;
      }
    },
  };
}

function requireWalk(state) {
  if (state.mode === "sail") {
    throw new Error("You are sailing. Face a clear shore and land with Q before walking.");
  }
  if (state.mode !== "walk" || !state.player) {
    throw new Error("Expected first person. Open Roadfolk with ?walk&agent.");
  }
}

// `heading` and `pitch` (radians, as `player` reports them) turn to an exact pose instead of
// towards `target`; they need `face`. tools/map-shot.mjs uses them to restore a recorded view.
// Without `timeout` the budget is TIMEOUT_MS, or STEP_MS per step of the first planned route
// plus 10 s when that is longer, so a cross-map walk isn't cut short.
export async function walkTo({ session, target, face = false, run = false, within = 1, timeout, signal, heading, pitch = PITCH }, runner = browser(session)) {
  const tile = parseTile(target);
  const scaled = timeout === undefined;
  if (scaled) timeout = TIMEOUT_MS;
  if (!session || !tile || !Number.isFinite(within) || within < 0 || !Number.isSafeInteger(timeout) || timeout <= 0 ||
      !Number.isFinite(pitch) || (heading !== undefined && (!face || !Number.isFinite(heading)))) {
    throw new Error("Usage: node tools/walk-to.mjs --session NAME [--face [--heading RAD] [--pitch RAD]] COL,ROW [--run] [--within N] [--timeout ms]");
  }
  const goal = coordinates(tile);
  const begun = runner.now();
  let deadline = begun + timeout, planned = false;
  const remaining = () => Math.ceil(deadline - runner.now());
  let lastProgress = runner.now(), best = Infinity, backedOff = false, player;
  try {
    while (remaining() > 0) {
      const state = await runner.read(remaining());
      signal?.throwIfAborted();
      requireWalk(state);
      player = state.player;
      const distance = p => Math.hypot(p.x - player.x, p.y - player.y);
      const arrived = within === 0 ? player.tile[0] === tile[0] && player.tile[1] === tile[1] : distance(goal) <= within * STEP;
      const tilt = pitch - player.pitch;
      const level = Math.abs(tilt) <= TOLERANCE;
      if (level && !face && arrived) return player;

      // Replan from the latest pose (including a slide or a new tree). Aim along straight
      // runs the graph vouches for. Route length, not crow-flight distance, tracks progress.
      const path = face || arrived ? [] : findPath(state.grid, player.tile, tile, within);
      if (scaled && !planned && path.length) {
        deadline = Math.max(deadline, begun + Math.ceil(routeLength([player.tile, ...path]) / STEP - 1e-6) * STEP_MS + 10000);
        planned = true;
      }
      // Head for the furthest node of the route that a straight line on the graph reaches:
      // along a hex direction, or 30° off two of them, which cuts a zigzag without a turn per
      // step. The route's shape before that node doesn't matter.
      let waypoint = goal, steps = 0, line = 0;
      for (let k = path.length - 1; k >= 0; k--) {
        line = straightRun(state.grid, player.tile, path[k]);
        if (line) {
          waypoint = coordinates(path[k]);
          steps = k + 1;
          break;
        }
      }
      const delta = (heading ?? Math.atan2(waypoint.y - player.y, waypoint.x - player.x)) - player.heading;
      const turn = Math.atan2(Math.sin(delta), Math.cos(delta));
      const aligned = Math.abs(turn) <= TOLERANCE || (heading === undefined && distance(waypoint) < 0.01);
      if (level && face && aligned) return player;
      // Route length still to go (a diagonal is √3 steps long), so a replan onto diagonals
      // doesn't read as lost ground.
      const rest = steps ? routeLength(path.slice(steps - 1)) : routeLength([player.tile, ...path]);
      const error = (face ? 0 : rest + distance(waypoint)) + Math.abs(tilt) + Math.abs(turn);
      if (error < best - 0.02) {
        best = error;
        lastProgress = runner.now();
      } else if (!backedOff && !face && runner.now() - lastProgress >= BACKOFF_MS) {
        // Pressed into a corner the graph missed: step back from it, then measure afresh.
        backedOff = true;
        await runner.press(["s"], 350, remaining());
        best = Infinity;
        lastProgress = runner.now();
        continue;
      } else if (runner.now() - lastProgress >= STALL_MS) {
        throw new Error(`Blocked: no progress from ${player.tile} toward ${target} for ${STALL_MS} ms`);
      }

      // Walk::input uses radians/second for arrows and ground units/second for W.
      let keys, seconds;
      if (!level) {
        keys = [tilt > 0 ? "ArrowUp" : "ArrowDown"];
        seconds = Math.abs(tilt) / 1.4;
      } else if (!aligned) {
        keys = [turn > 0 ? "ArrowLeft" : "ArrowRight"];
        seconds = Math.abs(turn) / 1.7;
      } else {
        keys = run ? ["Shift", "w"] : ["w"];
        // When the destination is blocked and we're already on the last reachable tile,
        // nudge just far enough to enter the requested radius, not into the wall.
        const travel = path.length ? distance(waypoint) : distance(goal) - within * STEP;
        seconds = travel / (run ? 29 : 16);
      }
      const ms = Math.min(line >= 3 ? RUN_PRESS_MS : PRESS_MS, remaining() - SAMPLE_MS - 100, Math.max(40, Math.round(seconds * 1000)));
      if (ms < 40) break;
      await runner.press(keys, ms, remaining());
    }
    throw new Error(`Timed out after ${timeout} ms steering toward ${target}`);
  } catch (error) {
    error.player = player;
    throw error;
  }
}

const same = (a, b) => a?.[0] === b?.[0] && a?.[1] === b?.[1];

// Pitches to try after the view's own, should the walker stand a little off the stand's centre.
const LOOK_RETRIES = [-0.1, 0.1, -0.25];

/**
 * Visit ruin `ruin` (an index into the snapshot's `ruins`): run to its `view.stand`, face its
 * centre tile at `view.pitch` and check `player.facingRuin`. Or enter region `region` (an index
 * into `regions`): run to its `near` tile and check `player.region`. The stand and tile are read
 * once, at the start. Resolves with `{ruin, title, stand, looking, player}` or `{region, name,
 * near, entered, player}`; rejects when there is no reachable stand or tile, the walk fails, or
 * the walker doesn't end up looking at the ruin or inside the region.
 */
export async function visit({ session, ruin, region, timeout, signal }, runner = browser(session)) {
  const index = ruin ?? region;
  if (!session || !Number.isSafeInteger(index) || index < 0 || (ruin !== undefined) === (region !== undefined)) {
    throw new Error("Usage: node tools/walk-to.mjs --session NAME --ruin N | --region N [--timeout ms]");
  }
  const started = runner.now();
  const left = () => timeout === undefined ? undefined : Math.max(1, Math.ceil(started + timeout - runner.now()));
  const state = await runner.read(2000);
  requireWalk(state);
  const list = ruin !== undefined ? state.ruins : state.regions;
  const entry = list?.[index];
  if (!entry) throw new Error(`No ${ruin !== undefined ? "ruin" : "region"} ${index}; the snapshot lists ${list?.length ?? 0}`);
  const walk = options => walkTo({ session, signal, run: true, within: 0, ...options, timeout: left() }, runner);
  if (region !== undefined) {
    if (!entry.near) throw new Error(`No reachable tile inside region ${index} (${entry.name})`);
    await walk({ target: entry.near.join() });
    const after = await runner.read(2000);
    const result = { region, name: entry.name, near: entry.near, entered: after.player.region === region, player: after.player };
    if (!result.entered) throw Object.assign(new Error(`Walked to ${entry.near} but player.region is ${after.player.region}`), { player: after.player, result });
    return result;
  }
  if (!entry.view) throw new Error(`No reachable viewpoint of ruin ${index} (${entry.title})`);
  const stand = entry.view.stand;
  let player = await walk({ target: stand.join() });
  const target = entry.tile.join();
  for (const extra of [0, ...LOOK_RETRIES]) {
    player = await walk({ target, face: true, pitch: entry.view.pitch + extra });
    if (player.facingRuin === ruin) break;
  }
  const result = { ruin, title: entry.title, stand, looking: player.facingRuin === ruin, onStand: same(player.tile, stand), player };
  if (!result.looking) throw Object.assign(new Error(`At ${player.tile} but facing ${player.facing}, not ruin ${ruin}`), { player, result });
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const { values, positionals } = parseArgs({ allowPositionals: true, options: {
      session: { type: "string" }, face: { type: "boolean" }, run: { type: "boolean" },
      within: { type: "string", default: "1" }, timeout: { type: "string" },
      heading: { type: "string" }, pitch: { type: "string" }, ruin: { type: "string" }, region: { type: "string" },
    } });
    const number = value => value === undefined ? undefined : Number(value);
    if (values.ruin !== undefined || values.region !== undefined) {
      if (positionals.length) throw new Error("Usage: --ruin N and --region N take no COL,ROW");
      console.log(JSON.stringify(await visit({ session: values.session, ruin: number(values.ruin), region: number(values.region),
        timeout: number(values.timeout), signal: interruptSignal() })));
    } else {
      const target = positionals.length === 1 ? positionals[0] : undefined;
      console.log(JSON.stringify(await walkTo({ ...values, target, signal: interruptSignal(), within: Number(values.within),
        timeout: number(values.timeout), heading: number(values.heading), pitch: number(values.pitch) })));
    }
  } catch (error) {
    if (error.result) console.log(JSON.stringify(error.result));
    else if (error.player) console.log(JSON.stringify(error.player));
    console.error(error.message);
    process.exitCode = 1;
  }
}
