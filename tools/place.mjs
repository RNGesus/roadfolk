// One first-person placement using only the ordinary palette, walking and clicks.
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { gameState } from "./game-state.mjs";
import { batch, coordinates, interruptSignal, parseTile, walkTo } from "./walk-to.mjs";

export function placeArgs(args) {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: {
    session: { type: "string" }, near: { type: "string" }, connect: { type: "boolean", default: false },
  } });
  const near = parseTile(values.near);
  if (!values.session || positionals.length !== 1 || !/^[A-Za-z]+$/.test(positionals[0]) ||
      (values.near !== undefined && !near)) {
    throw new Error("Usage: node tools/place.mjs --session NAME KIND [--near COL,ROW] [--connect]");
  }
  return { session: values.session, kind: positionals[0], near, connect: values.connect };
}

function browser(session, signal) {
  return {
    read: timeout => gameState({ session, timeout }),
    screen: (tile, timeout) => gameState({ session, screen: tile.join(), timeout }),
    input: (commands, timeout) => batch(session, commands, timeout),
    walk: (target, face, timeout) => walkTo({ session, target: target.join(), face, run: true, within: 0, timeout, signal }),
  };
}

function nearest(sites, near) {
  if (!near) return sites[0]; // already sorted by distance to player
  const origin = coordinates(near);
  const distance = ({ tile }) => {
    const p = coordinates(tile);
    return Math.hypot(p.x - origin.x, p.y - origin.y);
  };
  return sites.toSorted((a, b) => distance(a) - distance(b))[0];
}

const same = (a, b) => a?.[0] === b[0] && a?.[1] === b[1];
const move = ({ x, y }) => ["mouse", "move", String(x), String(y)];
const click = [["mouse", "down", "left"], ["mouse", "up", "left"]];

export async function place({ session, kind, near, connect, signal }, runner = browser(session, signal)) {
  const started = performance.now();
  const result = { kind, site: null, stand: null, connected: null };
  let state, controlling = false, clicked = false;
  const building = s => s.buildings.find(b => b.kind === kind && same(b.tile, result.site));
  function budget(limit = 2000) {
    signal?.throwIfAborted();
    const ms = Math.ceil(started + 29000 - performance.now());
    if (ms <= 0) throw new Error("Placement timed out");
    return Math.min(ms, limit);
  }
  async function wait(description, check) {
    const until = performance.now() + budget();
    do {
      state = await runner.read(budget());
      if (state.mode !== "walk") throw new Error("Expected first person. Open Roadfolk with ?walk&agent.");
      if (check(state)) return;
      await delay(100);
    } while (performance.now() < until);
    throw new Error(`Timed out waiting for ${description} (tool=${state.tool}, hover=${state.hover}, ${state.hoverReason ?? state.panel})`);
  }
  async function aim({ tile, stand }, tool) {
    await runner.walk(stand, false, budget(14000));
    await runner.walk(tile, true, budget(5000));
    const point = await runner.screen(tile, budget());
    if (!point) throw new Error(`${tool} target ${tile} off screen from ${stand}`);
    await runner.input([move(point)], budget());
    await wait(`${tool} hover at ${tile}`, s => s.tool === tool && same(s.hover, tile));
    if (!state.hoverLegal) throw new Error(`Illegal ${tool} at ${tile}: ${state.hoverReason}`);
  }
  try {
    await wait("walk", () => true);
    controlling = true;
    if (state.panel !== "palette") {
      await runner.input([["press", "b"]], budget());
      await wait("build palette", s => s.panel === "palette");
    }
    if (!Object.hasOwn(state.buildTargets ?? {}, kind)) throw new Error(`No palette entry for ${kind}`);
    await runner.input([move(state.buildTargets[kind]), ...click], budget());
    await wait(`${kind} selection`, s => s.tool === kind && s.panel === "none");
    const site = nearest(state.sites, near);
    if (!site) throw new Error(`No reachable ${kind} site nearby`);
    result.site = site.tile;
    result.stand = site.stand;
    await aim(site, kind);
    if (building(state)) throw new Error(`${kind} already at ${site.tile}`);
    clicked = true;
    await runner.input(click, budget());
    await wait(`${kind} at ${site.tile}`, building);
    result.connected = building(state).connected !== false;
    if (connect && !result.connected) {
      const [x, y] = site.tile;
      const gate = [x + y % 2, y + 1];
      if (!same(state.roads.start, gate) || !state.roadTarget) throw new Error(`No reachable linked flag from ${gate}`);
      await aim(state.roadTarget, "road");
      if (!same(state.roads.start, gate)) throw new Error(`Lost road start at ${gate}`);
      await runner.input(click, budget());
      await wait(`connection from ${gate}`, s => !s.roads.start && building(s) && building(s).connected !== false);
      result.connected = true;
    }
  } catch (error) {
    result.reason = error.message;
    if (controlling) {
      // Selecting Road again always cancels a start, even if the snapshot lags the click.
      // Escape could instead open the menu. Walk batches release their own keys.
      try {
        await runner.input([["mouse", "up", "left"], ["press", "2"], ["wait", "330"]], 1000);
        const final = await runner.read(750);
        if (clicked && building(final)) result.connected = building(final).connected !== false;
        if (final.roads.start) throw new Error("Road still selected");
      } catch (cleanup) { result.reason += `; cleanup failed: ${cleanup.message}`; }
    }
  }
  return { ...result, elapsedMs: Math.round(performance.now() - started) };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let result;
  try { result = await place({ ...placeArgs(process.argv.slice(2)), signal: interruptSignal() }); }
  catch (error) { result = { reason: error.message }; }
  console.log(JSON.stringify(result));
  if (result.reason) process.exitCode = 1;
}
