// Node 22+. Steer the existing walk by ordinary keyboard input, never by writing game state.
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { gameState } from "./game-state.mjs";

// walk/ground.rs: odd rows are half a step east, and rows grow south.
const STEP = 18;
const PITCH = -0.15;
const TOLERANCE = 0.08;
const SAMPLE_MS = 330; // allow a new 4 Hz snapshot after keyup, including while paused
const STALL_MS = 4000;

function browser(session) {
  return {
    now: () => performance.now(),
    read: timeout => gameState({ session, timeout }),
    press(keys, ms, timeout) {
      const up = keys.toReversed().map(key => ["keyup", key]);
      const commands = [...keys.map(key => ["keydown", key]), ["wait", String(ms)], ...up, ["wait", String(SAMPLE_MS)]];
      try {
        execFileSync("agent-browser", ["--session", session, "batch", "--bail"], {
          input: JSON.stringify(commands), timeout, stdio: ["pipe", "ignore", "pipe"],
        });
      } catch (error) {
        // A failed batch may have stopped between keydown and keyup.
        for (const command of up) {
          try { execFileSync("agent-browser", ["--session", session, ...command], { timeout: 1000, stdio: "ignore" }); }
          catch { /* report the original error */ }
        }
        throw error;
      }
    },
  };
}

export async function walkTo({ session, target, face = false, run = false, within = 1, timeout = 30000 }, runner = browser(session)) {
  if (!session || !/^\d+,\d+$/.test(target) || !target.split(",").map(Number).every(Number.isSafeInteger) ||
      !Number.isFinite(within) || within < 0 || !Number.isSafeInteger(timeout) || timeout <= 0) {
    throw new Error("Usage: node tools/walk-to.mjs --session NAME [--face] COL,ROW [--run] [--within N] [--timeout ms]");
  }
  const [col, row] = target.split(",").map(Number);
  const x = (col + (row % 2) / 2) * STEP;
  const y = -row * STEP * Math.sqrt(3) / 2;
  const deadline = runner.now() + timeout;
  const remaining = () => Math.ceil(deadline - runner.now());
  let lastProgress = runner.now(), best = Infinity, player;
  try {
    while (remaining() > 0) {
      const state = await runner.read(remaining());
      if (state.mode !== "walk" || !state.player) throw new Error("Expected first person. Open Roadfolk with ?walk&agent.");
      player = state.player;
      const dx = x - player.x, dy = y - player.y;
      const distance = Math.hypot(dx, dy);
      const delta = Math.atan2(dy, dx) - player.heading;
      const turn = Math.atan2(Math.sin(delta), Math.cos(delta)); // shortest turn, even after multiple revolutions
      const tilt = PITCH - player.pitch;
      const arrived = within === 0 ? player.tile[0] === col && player.tile[1] === row : distance <= within * STEP;
      const level = Math.abs(tilt) <= TOLERANCE;
      const aligned = Math.abs(turn) <= TOLERANCE || distance < 0.01;
      if (level && (face ? aligned : arrived)) return player;

      // Count initial aiming as progress too. A blocked walker must actually get closer;
      // wiggling or sliding sideways doesn't reset the deadline.
      const error = (face ? 0 : distance) + Math.abs(tilt) + Math.abs(turn);
      if (error < best - 0.02) {
        best = error;
        lastProgress = runner.now();
      } else if (runner.now() - lastProgress >= STALL_MS) {
        throw new Error(`Blocked: no progress toward ${target} for ${STALL_MS} ms`);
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
        seconds = distance / (run ? 29 : 16);
      }
      const ms = Math.min(600, Math.max(40, Math.round(seconds * 1000)));
      if (remaining() < ms + SAMPLE_MS) break;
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
    } });
    const target = positionals.length === 1 ? positionals[0] : undefined;
    console.log(JSON.stringify(await walkTo({ ...values, target, within: Number(values.within), timeout: Number(values.timeout) })));
  } catch (error) {
    if (error.player) console.log(JSON.stringify(error.player));
    console.error(error.message);
    process.exitCode = 1;
  }
}
