// Node 22+. Read the ?agent snapshot in an already open, named browser session.
import { execFileSync } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { Script } from "node:vm";

export function readState(session, timeout, expression = "window.roadfolk?.state() ?? null") {
  const output = execFileSync("agent-browser", ["--session", session, "--json", "eval", expression],
    { encoding: "utf8", timeout, stdio: ["ignore", "pipe", "pipe"] });
  return JSON.parse(output).data.result;
}

export function select(state, path) {
  if (path === undefined) return state;
  for (const key of path.split(".")) {
    if (!key || !state || typeof state !== "object" || !Object.hasOwn(state, key)) {
      throw new Error(`Unknown state path: ${path}`);
    }
    state = state[key];
  }
  return state;
}

export async function gameState({ session, path, wait, screen, timeout = 10000 }, run = readState) {
  if (!session || !Number.isSafeInteger(timeout) || timeout <= 0) {
    throw new Error("Usage: node tools/game-state.mjs --session NAME [path | --screen COL,ROW] [--wait 'state.tick > 20' --timeout ms]");
  }
  if (screen !== undefined) {
    if (path !== undefined || wait !== undefined) throw new Error("Use --screen without a path or --wait");
    if (!/^\d+,\d+$/.test(screen)) throw new Error("--screen expects COL,ROW");
    const [col, row] = screen.split(",").map(Number);
    // Only numeric coordinates reach the page. Distinguish an off-screen tile from missing ?agent.
    const reply = run(session, timeout, `window.roadfolk?.state() && ({point: window.roadfolk.screen(${col},${row})})`);
    if (!reply) throw new Error("No state yet. Open Roadfolk with ?agent or use --wait.");
    return reply.point;
  }
  // Trusted local JS only. Keep the predicate out of the page and bound accidental loops.
  const predicate = wait === undefined ? null : new Script(`
    const check = (${wait});
    typeof check === "function" ? check(state) : check;
  `);
  const deadline = performance.now() + timeout;
  let remaining = timeout;
  while (remaining > 0) {
    const state = run(session, remaining);
    if (!predicate) {
      if (!state) throw new Error("No state yet. Open Roadfolk with ?agent or use --wait.");
      return select(state, path);
    }
    if (state) {
      // A fixed bound for runaway predicates; the overall deadline is checked by the loop.
      const match = predicate.runInNewContext({ state }, { timeout: 100 });
      if (typeof match !== "boolean") throw new Error("--wait expects a boolean expression on state");
      if (match) return select(state, path);
    }
    const pause = Math.min(250, deadline - performance.now());
    if (pause <= 0) break;
    await delay(pause);
    remaining = Math.ceil(deadline - performance.now());
  }
  throw new Error(`Timed out after ${timeout} ms waiting for Roadfolk state`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const { values, positionals } = parseArgs({ allowPositionals: true, options: {
      session: { type: "string" }, screen: { type: "string" }, wait: { type: "string" }, timeout: { type: "string", default: "10000" },
    } });
    if (positionals.length > 1) throw new Error("Expected at most one dotted path");
    console.log(JSON.stringify(await gameState({ ...values, path: positionals[0], timeout: Number(values.timeout) })));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
