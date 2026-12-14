// Split a road with one flag in first person, using only the 1 key, walking and clicks.
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { browser, click, move, resume, same } from "./place.mjs";
import { coordinates, interruptSignal, parseTile } from "./walk-to.mjs";

const USAGE = "Usage: node tools/place-flag.mjs --session NAME [COL,ROW | --busiest] [--no-pause]";

export function placeFlagArgs(args) {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: {
    session: { type: "string" }, busiest: { type: "boolean", default: false },
    "no-pause": { type: "boolean", default: false },
  } });
  const near = positionals.length === 1 ? parseTile(positionals[0]) : null;
  if (!values.session || positionals.length > 1 || (positionals.length === 1 && !near) || (near && values.busiest)) {
    throw new Error(USAGE);
  }
  return { session: values.session, near, busiest: values.busiest, pause: !values["no-pause"] };
}

const distance = (a, b) => {
  const p = coordinates(a), q = coordinates(b);
  return Math.hypot(p.x - q.x, p.y - q.y);
};
const key = tile => tile.join();

/**
 * Candidate `sites` (with the flag tool: `{tile, stand, road:[end, end]}`) in the order to try.
 * `near`: nearest that tile first. `busy` (a `congestion` entry): sites on roads that end at
 * that flag, the longest such road first (most listed splits), each from its middle outwards,
 * since halving a long road doubles its carriers. Otherwise nearest the player, as listed.
 */
export function rankFlagSites(sites, { near, busy } = {}) {
  if (near) return sites.toSorted((a, b) => distance(a.tile, near) - distance(b.tile, near));
  if (!busy) return sites;
  const roads = new Map();
  for (const site of sites) {
    if (!site.road?.some(end => same(end, busy.tile))) continue;
    const id = site.road.map(key).sort().join("|");
    if (!roads.has(id)) roads.set(id, []);
    roads.get(id).push(site);
  }
  return [...roads.values()].sort((a, b) => b.length - a.length).flatMap(road => {
    // A road's splits run between its ends; its middle is halfway along from the busy flag.
    const from = site => distance(site.tile, busy.tile);
    const ordered = road.toSorted((a, b) => from(a) - from(b));
    const middle = ordered[Math.floor((ordered.length - 1) / 2)];
    return ordered.toSorted((a, b) => Math.abs(from(a) - from(middle)) - Math.abs(from(b) - from(middle)) ||
      from(b) - from(a));
  });
}

export async function placeFlag({ session, near, busiest, pause = true, signal }, runner = browser(session, signal)) {
  const started = performance.now();
  const result = { site: null, stand: null, road: null, flags: null, segments: null };
  let state, unpaused = false, selected = false, clicked = false;
  function budget(limit = 2000) {
    signal?.throwIfAborted();
    const ms = Math.ceil(started + 34000 - performance.now());
    if (ms <= 0) throw new Error("Flag placement timed out");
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
  const split = before => s => s.roads.flags === before.flags + 1 && s.roads.segments === before.segments + 1;
  const ready = s => s.tool === "flag" && s.panel === "none" && Array.isArray(s.sites);
  function candidates(s, tried) {
    const sites = (s.sites ?? []).filter(site => !tried.has(key(site.tile)));
    if (!busiest) return rankFlagSites(sites, { near });
    for (const busy of s.congestion ?? []) {
      const ranked = rankFlagSites(sites, { busy });
      if (ranked.length) return (result.busiest = busy, ranked);
    }
    return [];
  }
  try {
    await wait("walk", () => true);
    unpaused = pause && state.paused === false;
    if (unpaused) {
      await runner.input([["press", "Space"]], budget());
      await wait("pause", s => s.paused);
      result.pausedForCall = true;
    }
    if (busiest && !state.congestion?.length) throw new Error("No congested flag (6 or more goods)");
    // 1 selects flags (and closes the palette); it never touches the walk.
    await runner.input([["press", "1"]], budget());
    selected = true;
    await wait("flag tool", ready);
    const tried = new Set();
    let site = candidates(state, tried)[0];
    if (!site && busiest) {
      // Sites are listed only within 12 steps: walk towards the busiest flag and look again.
      const busy = state.congestion[0];
      await runner.walk(busy.tile, false, budget(14000), 3);
      await wait("flag sites", ready);
      site = candidates(state, tried)[0];
    }
    if (!site) {
      throw new Error(busiest ? "No reachable split site on a road at a congested flag" : "No reachable flag site on a road nearby");
    }
    await attempts(site, tried);
  } catch (error) {
    result.reason = error.message;
  } finally {
    if (selected) {
      // Escape drops the flag tool (to inspect). With inspect already selected it would open
      // the menu, so only send it while the flag tool is shown.
      try {
        const now = await runner.read(1000);
        if (now.tool === "flag" && now.panel === "none") await runner.input([["mouse", "up", "left"], ["press", "Escape"], ["wait", "330"]], 1000);
      } catch (cleanup) { result.reason = `${result.reason ? `${result.reason}; ` : ""}cleanup failed: ${cleanup.message}`; }
    }
    if (unpaused) {
      const failed = await resume(runner);
      if (failed) result.reason = `${result.reason ? `${result.reason}; ` : ""}resume failed: ${failed}`;
    }
  }
  return { ...result, elapsedMs: Math.round(performance.now() - started) };

  async function attempts(site, tried) {
    for (;;) {
      Object.assign(result, { site: site.tile, stand: site.stand, road: site.road ?? null });
      tried.add(key(site.tile));
      clicked = false;
      try {
        await runner.walk(site.stand, false, budget(14000));
        await runner.walk(site.tile, true, budget(5000));
        const point = await runner.screen(site.tile, budget());
        if (!point) throw new Error(`Flag target ${site.tile} off screen from ${site.stand}`);
        await runner.input([move(point)], budget());
        await wait(`flag hover at ${site.tile}`, s => s.tool === "flag" && same(s.hover, site.tile));
        if (!state.hoverLegal) throw new Error(`Illegal flag at ${site.tile}: ${state.hoverReason}`);
        // Another flag nearby, or the road moved: a legal off-road flag would split nothing.
        if (!state.sites?.some(s => same(s.tile, site.tile))) throw new Error(`No longer a road split at ${site.tile}`);
        const before = state.roads;
        clicked = true;
        await runner.input(click, budget());
        await wait(`split at ${site.tile}`, s => split(before)(s) || (same(s.hover, site.tile) && !s.hoverLegal));
        if (!split(before)(state)) throw new Error(`Flag at ${site.tile} did not split a road (flags ${before.flags} → ${state.roads.flags})`);
        result.flags = state.roads.flags;
        result.segments = state.roads.segments;
        return;
      } catch (error) {
        if (tried.size >= 3) throw error;
        await wait("updated flag sites", ready);
        // Never click twice on one ambiguous attempt; a missing split after a click is final.
        if (clicked) throw error;
        const next = candidates(state, tried)[0];
        if (!next) throw error;
        (result.retries ??= []).push({ tile: site.tile, reason: error.message });
        site = next;
      }
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let result;
  try { result = await placeFlag({ ...placeFlagArgs(process.argv.slice(2)), signal: interruptSignal() }); }
  catch (error) { result = { reason: error.message }; }
  console.log(JSON.stringify(result));
  if (result.reason) process.exitCode = 1;
}
