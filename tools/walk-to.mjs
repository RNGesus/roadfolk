// Node 22+. Steer the existing walk by ordinary keyboard input, never by writing game state.
import { execFileSync } from "node:child_process";
import { setImmediate as yieldTurn } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { readState } from "./game-state.mjs";

// walk/ground.rs: odd rows are half a step east, and rows grow south.
const STEP = 18;
const PITCH = -0.15;
const TOLERANCE = 0.08;
const SAMPLE_MS = 330; // allow a new 4 Hz snapshot after keyup, including while paused
const STALL_MS = 4000;
// After this long without progress, back off once (S) and replan before giving up.
const BACKOFF_MS = 2000;

export function coordinates([col, row]) {
  return { x: (col + (row % 2) / 2) * STEP, y: -row * STEP * Math.sqrt(3) / 2 };
}

export function parseTile(value) {
  if (typeof value !== "string" || !/^\d+,\d+$/.test(value)) return null;
  const tile = value.split(",").map(Number);
  return tile.every(Number.isSafeInteger) ? tile : null;
}

// Shortest route on the sampled collision graph. The bits follow sim::Map::neighbor.
// Prefer the actual goal; if blocked (e.g. HQ), accept a reachable centre within range.
export function findPath(grid, start, target, within = 0) {
  if (!grid?.length) throw new Error("Missing walk grid. Rebuild and open ?walk&agent.");
  const width = grid[0].length;
  const index = ([x, y]) => y * width + x;
  const parent = new Int32Array(width * grid.length).fill(-1);
  const queue = [start];
  parent[index(start)] = index(start);
  const goal = coordinates(target);
  let end;
  for (let head = 0; head < queue.length; head++) {
    const tile = queue[head], [x, y] = tile;
    if (x === target[0] && y === target[1]) { end = tile; break; }
    if (!end && within > 0) {
      const p = coordinates(tile);
      if (Math.hypot(p.x - goal.x, p.y - goal.y) <= within * STEP + 1e-6) end = tile;
    }
    const right = x + y % 2;
    const adjacent = [[x + 1, y], [right, y + 1], [right - 1, y + 1], [x - 1, y], [right - 1, y - 1], [right, y - 1]];
    for (let d = 0; d < 6; d++) {
      if (!(grid[y][x] & (1 << d))) continue;
      const next = adjacent[d], id = index(next);
      if (parent[id] !== -1) continue;
      parent[id] = index(tile);
      queue.push(next);
    }
  }
  if (!end) throw new Error(`No walkable path from ${start} to ${target} within ${within} steps`);
  const path = [];
  for (let i = index(end); i !== index(start); i = parent[i]) path.push([i % width, Math.floor(i / width)]);
  return path.reverse();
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

// `heading` and `pitch` (radians, as `player` reports them) turn to an exact pose instead of
// towards `target`; they need `face`. tools/map-shot.mjs uses them to restore a recorded view.
export async function walkTo({ session, target, face = false, run = false, within = 1, timeout = 30000, signal, heading, pitch = PITCH }, runner = browser(session)) {
  const tile = parseTile(target);
  if (!session || !tile || !Number.isFinite(within) || within < 0 || !Number.isSafeInteger(timeout) || timeout <= 0 ||
      !Number.isFinite(pitch) || (heading !== undefined && (!face || !Number.isFinite(heading)))) {
    throw new Error("Usage: node tools/walk-to.mjs --session NAME [--face [--heading RAD] [--pitch RAD]] COL,ROW [--run] [--within N] [--timeout ms]");
  }
  const goal = coordinates(tile);
  const deadline = runner.now() + timeout;
  const remaining = () => Math.ceil(deadline - runner.now());
  let lastProgress = runner.now(), best = Infinity, backedOff = false, player;
  try {
    while (remaining() > 0) {
      const state = await runner.read(remaining());
      signal?.throwIfAborted();
      if (state.mode !== "walk" || !state.player) throw new Error("Expected first person. Open Roadfolk with ?walk&agent.");
      player = state.player;
      const distance = p => Math.hypot(p.x - player.x, p.y - player.y);
      const arrived = within === 0 ? player.tile[0] === tile[0] && player.tile[1] === tile[1] : distance(goal) <= within * STEP;
      const tilt = pitch - player.pitch;
      const level = Math.abs(tilt) <= TOLERANCE;
      if (level && !face && arrived) return player;

      // Replan from the latest pose (including a slide or a new tree). Aim along straight
      // runs, never across a corner. Route length, not crow-flight distance, tracks progress.
      const path = face || arrived ? [] : findPath(state.grid, player.tile, tile, within);
      let waypoint = goal, steps = 0;
      const start = coordinates(player.tile);
      for (const node of path) {
        const p = coordinates(node);
        if (Math.hypot(p.x - start.x, p.y - start.y) < (steps + 1) * STEP - 0.01) break;
        waypoint = p;
        steps++;
      }
      const delta = (heading ?? Math.atan2(waypoint.y - player.y, waypoint.x - player.x)) - player.heading;
      const turn = Math.atan2(Math.sin(delta), Math.cos(delta));
      const aligned = Math.abs(turn) <= TOLERANCE || (heading === undefined && distance(waypoint) < 0.01);
      if (level && face && aligned) return player;
      const error = (face ? 0 : (path.length - steps) * STEP + distance(waypoint)) + Math.abs(tilt) + Math.abs(turn);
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
      const ms = Math.min(1200, remaining() - SAMPLE_MS - 100, Math.max(40, Math.round(seconds * 1000)));
      if (ms < 40) break;
      await runner.press(keys, ms, remaining());
    }
    throw new Error(`Timed out after ${timeout} ms steering toward ${target}`);
  } catch (error) {
    error.player = player;
    throw error;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const { values, positionals } = parseArgs({ allowPositionals: true, options: {
      session: { type: "string" }, face: { type: "boolean" }, run: { type: "boolean" },
      within: { type: "string", default: "1" }, timeout: { type: "string", default: "30000" },
      heading: { type: "string" }, pitch: { type: "string" },
    } });
    const target = positionals.length === 1 ? positionals[0] : undefined;
    const angle = value => value === undefined ? undefined : Number(value);
    console.log(JSON.stringify(await walkTo({ ...values, target, signal: interruptSignal(), within: Number(values.within),
      timeout: Number(values.timeout), heading: angle(values.heading), pitch: angle(values.pitch) })));
  } catch (error) {
    if (error.player) console.log(JSON.stringify(error.player));
    console.error(error.message);
    process.exitCode = 1;
  }
}
