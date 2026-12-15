// Place one flag in first person, using only the 1 and 2 keys, walking and clicks: split an
// existing road, or (--new) put a standalone hub flag on open ground and draw its trunk road.
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { browser, click, controller, hexDistance, key, nearer, planSplits, podStep, resume, roadChain, roadPath, same, turnAbout } from "./steer.mjs";
import { coordinates, interruptSignal, parseTile } from "./walk-to.mjs";

const USAGE = "Usage: node tools/place-flag.mjs --session NAME [COL,ROW | --busiest | --new --near COL,ROW [--connect-to COL,ROW [--split]] | --new --pod N [--split] | --split-road COL,ROW --to COL,ROW] [--no-pause]";

export function placeFlagArgs(args) {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: {
    session: { type: "string" }, busiest: { type: "boolean", default: false },
    new: { type: "boolean", default: false }, near: { type: "string" }, "connect-to": { type: "string" },
    split: { type: "boolean", default: false }, "split-road": { type: "string" }, to: { type: "string" },
    "no-pause": { type: "boolean", default: false }, pod: { type: "string" },
  } });
  const tile = positionals.length === 1 ? parseTile(positionals[0]) : null;
  const near = parseTile(values.near), connectTo = parseTile(values["connect-to"]);
  const road = [parseTile(values["split-road"]), parseTile(values.to)];
  if (values.pod !== undefined) {
    // The podPlan's hub: --near and --connect-to (the HQ flag) come from the plan.
    if (!values.session || !values.new || !/^[12]$/.test(values.pod) || positionals.length || values.busiest ||
        values.near !== undefined || values["connect-to"] !== undefined || values["split-road"] !== undefined || values.to !== undefined) {
      throw new Error(USAGE);
    }
    return { session: values.session, near: null, busiest: false, pause: !values["no-pause"], create: true, connectTo: null,
      split: values.split, pod: Number(values.pod) };
  }
  if (values["split-road"] !== undefined || values.to !== undefined) {
    if (!values.session || positionals.length || !road[0] || !road[1] || values.new || values.busiest ||
        values.near !== undefined || values["connect-to"] !== undefined || values.split) throw new Error(USAGE);
    return { session: values.session, near: null, busiest: false, pause: !values["no-pause"], splitRoad: road };
  }
  const bad = !values.session || positionals.length > 1 || (positionals.length === 1 && !tile) || (tile && values.busiest) ||
    (values.near !== undefined && !near) || (values["connect-to"] !== undefined && !connectTo) ||
    (values.new ? !near || tile || values.busiest || (values.split && !connectTo)
      : values.near !== undefined || values["connect-to"] !== undefined || values.split);
  if (bad) throw new Error(USAGE);
  const options = { session: values.session, near: tile ?? near, busiest: values.busiest, pause: !values["no-pause"] };
  return values.new ? { ...options, create: true, connectTo, split: values.split } : options;
}

const distance = (a, b) => {
  const p = coordinates(a), q = coordinates(b);
  return Math.hypot(p.x - q.x, p.y - q.y);
};

/**
 * Candidate `sites` (with the flag tool: `{tile, stand, road:[end, end]}`) in the order to try.
 * `near`: nearest that tile first. `busy` (a `congestion` entry): sites on roads that end at
 * that flag, the longest such road first (most listed splits), each from its middle outwards,
 * since halving a long road doubles its carriers. Otherwise nearest the player, as listed.
 */
export function rankFlagSites(sites, { near, busy } = {}) {
  if (near) return sites.toSorted((a, b) => nearer(near)(a.tile, b.tile));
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

/**
 * `openSites` (with a focus: `{tile, stand, free, roadLen?, linkTo?}`) for a new hub flag, in the
 * order to try: only those with a road to `connectTo` if given; those with at least four free
 * neighbours (a trunk and three spurs) if any; nearest `near` first. `prefer` (the planned hub,
 * `--pod`) goes first whenever it is still in the list after the road filter.
 */
export function rankOpenSites(sites, { near, connectTo, prefer = null } = {}) {
  let list = (sites ?? []).filter(s => !connectTo || (s.roadLen !== undefined && same(s.linkTo, connectTo)));
  const planned = prefer && list.find(s => same(s.tile, prefer));
  if (planned) return [planned, ...rankOpenSites(list.filter(s => s !== planned), { near })];
  if (list.some(s => s.free >= 4)) list = list.filter(s => s.free >= 4);
  return list.toSorted((a, b) => nearer(near)(a.tile, b.tile));
}

const flagReady = s => s.tool === "flag" && s.panel === "none" && Array.isArray(s.sites);

/**
 * Aim the started road at `target` (a `roadTargets` entry). When the hover lands on another tile
 * (picking from that stand hits a neighbour), nothing was clicked: walk round to the target's far
 * side, then a third side, take the stand the game lists from there and aim again.
 */
async function aimRoad(ctx, target, from) {
  for (let views = 0; ; views++) {
    try {
      return await ctx.aim(target, "road");
    } catch (error) {
      if (views >= 2 || same(ctx.state.hover, target.tile) || !same(ctx.state.roads.start, from)) throw error;
      await ctx.runner.walk(turnAbout(target.tile, target.stand, views === 0 ? 3 : 2), false, ctx.budget(20000), 2);
      await ctx.wait(`road targets from the ${views === 0 ? "far" : "third"} side`, s => Array.isArray(s.roadTargets));
      const again = ctx.state.roadTargets.find(t => same(t.tile, target.tile));
      if (!again) throw error;
      target = again;
    }
  }
}

/**
 * With a road started at `from` (or the flag tool on it: then 2 and a click start one), end it at
 * the flag `to` through `roadTargets`, which lists the focus targets first. Returns its steps.
 */
export async function drawRoad(ctx, from, to) {
  const { runner } = ctx;
  if (!same(ctx.state.roads.start, from)) {
    await runner.input([["press", "2"]], ctx.budget());
    await ctx.wait("road tool", s => s.tool === "road" && s.panel === "none");
    await ctx.aim({ tile: from }, "road");
    await runner.input(click, ctx.budget());
    await ctx.wait(`road start at ${from}`, s => same(s.roads.start, from) && Array.isArray(s.roadTargets));
  }
  const target = ctx.state.roadTargets?.find(t => same(t.tile, to));
  if (!target) {
    const missing = ctx.state.roadMissing?.find(t => same(t.tile, to));
    throw new Error(`No road from ${from} to ${to}: ${missing?.reason ?? "not a reachable linked flag"}`);
  }
  const before = ctx.state.roads.segments;
  await aimRoad(ctx, target, from);
  if (!same(ctx.state.roads.start, from)) throw new Error(`Lost road start at ${from}`);
  await runner.input(click, ctx.budget());
  await ctx.wait(`road ${from} to ${to}`, s => !s.roads.start && s.roads.segments === before + 1);
  if (!runner.full) return null;
  const path = roadPath((await runner.full(ctx.budget(5000))).roads.paths, from, to);
  return path ? path.length - 1 : null;
}

/**
 * Split the road between flags `a` and `b` (or a chain of its earlier splits) into 2–3 step
 * segments with the flag tool, each flag verified as a split. Uses only listed split sites (tiles
 * with a stand); a tile that can't take a flag lengthens a segment instead. A missed hover is
 * aimed again once; a tile that misses twice is left out and the segment planned again. A segment
 * no listed tile can split is left as it is and added to `unsplit` (`[from, to, steps]`). Returns
 * `{splits, unsplit}`; throws (with `error.splits`) when a click doesn't split the road.
 */
export async function splitRoad(ctx, a, b) {
  const { runner } = ctx;
  const splits = [], unsplit = [], skipped = new Set(), left = new Set();
  const fail = message => Object.assign(new Error(message), { splits });
  let pressed = false;
  for (;;) {
    // Along a road split before (an earlier, unfinished call): the first segment still too long.
    const paths = (await runner.full(ctx.budget(5000))).roads.paths;
    const chain = roadChain(paths, a, b);
    if (!chain) throw fail(`No road between ${a} and ${b} to split`);
    const at = chain.findIndex((f, i) => i > 0 && !left.has(`${chain[i - 1]}|${f}`) && roadPath(paths, chain[i - 1], f).length > 4);
    if (at < 0) return { splits, unsplit };
    const from = chain[at - 1], to = chain[at];
    const path = roadPath(paths, from, to), len = path.length - 1;
    if (!pressed) await runner.input([["press", "1"]], ctx.budget());
    pressed = true;
    const middle = path[Math.floor(len / 2)];
    if (!await ctx.focus({ near: middle }, `split sites near ${middle}`, flagReady)) await ctx.wait("flag tool", flagReady);
    const listed = new Map(ctx.state.sites.filter(s => !skipped.has(key(s.tile)) && path.some(t => same(t, s.tile)))
      .map(s => [key(s.tile), s]));
    const plan = planSplits(len, i => listed.has(key(path[i])));
    if (!plan.length) {
      left.add(`${from}|${to}`);
      unsplit.push([from, to, len]);
      continue;
    }
    const site = listed.get(key(path[plan[0]]));
    ctx.extend(25000);
    const before = ctx.state.roads;
    let aimed = false;
    for (let attempt = 0; attempt < 2 && !aimed; attempt++) {
      try {
        await ctx.aim(site, "flag");
        aimed = ctx.state.sites?.some(s => same(s.tile, site.tile));
      } catch (error) {
        if (!/hover|off screen|Illegal/.test(error.message)) throw Object.assign(error, { splits });
      }
    }
    if (!aimed) {
      skipped.add(key(site.tile));
      continue;
    }
    await runner.input(click, ctx.budget());
    const split = s => s.roads.flags === before.flags + 1 && s.roads.segments === before.segments + 1;
    await ctx.wait(`split at ${site.tile}`, s => split(s) || (same(s.hover, site.tile) && !s.hoverLegal));
    if (!split(ctx.state)) throw fail(`Flag at ${site.tile} did not split the road ${from}–${to}`);
    splits.push(site.tile);
  }
}

/** Drop a started road (2) and any tool (Escape, only while one is shown: else it opens the menu). */
export async function dropTools(runner) {
  const now = await runner.read(1000);
  const commands = [["mouse", "up", "left"]];
  if (now.roads?.start) commands.push(["press", "2"], ["wait", "330"]);
  if (["flag", "road"].includes(now.tool) && now.panel === "none") commands.push(["press", "Escape"], ["wait", "330"]);
  await runner.input(commands, 1500);
}

export async function placeFlag(options, runner = browser(options.session, options.signal)) {
  const { busiest, create = false, split = false, splitRoad: road = null, pause = true, pod = null, signal } = options;
  let { near, connectTo = null } = options, prefer = null;
  const ctx = controller(runner, { limit: create || road ? 45000 : 34000, signal, timeout: "Flag placement timed out" });
  const started = performance.now();
  const result = { site: null, stand: null, road: null, flags: null, segments: null, flag: null, connectedTo: null, roadLen: null, splits: [] };
  if (near || pod) result.distanceToNear = null;
  let unpaused = false, selected = false, focused = false, clicked = false;
  const wait = (description, check) => ctx.wait(description, check);
  function candidates(s, tried) {
    if (create) return rankOpenSites((s.openSites ?? []).filter(site => !tried.has(key(site.tile))), { near, connectTo, prefer });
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
    unpaused = pause && ctx.state.paused === false;
    if (unpaused) {
      await runner.input([["press", "Space"]], ctx.budget());
      await wait("pause", s => s.paused);
      result.pausedForCall = true;
    }
    if (pod) {
      ({ near, connectTo, prefer } = podStep(ctx.state.podPlan, pod, "hub"));
      result.pod = pod;
    }
    if (busiest && !ctx.state.congestion?.length) throw new Error("No congested flag (6 or more goods)");
    if (road) {
      // Split an existing road between two flags, e.g. one a --split left unfinished.
      const paths = (await runner.full(ctx.budget(5000))).roads.paths;
      const chain = roadChain(paths, road[0], road[1]);
      if (!chain) throw new Error(`No road or split road between ${road[0]} and ${road[1]}`);
      const roadLen = chain.slice(1).reduce((sum, f, i) => sum + roadPath(paths, chain[i], f).length - 1, 0);
      Object.assign(result, { road, flag: null, connectedTo: road[1], roadLen });
      selected = focused = true;
      Object.assign(result, await splitRoad(ctx, road[0], road[1]));
      result.flags = ctx.state.roads.flags;
      result.segments = ctx.state.roads.segments;
    } else await single();
  } catch (error) {
    result.reason = error.message;
    if (error.splits) result.splits = error.splits;
  } finally {
    if (selected) {
      try { await dropTools(runner); }
      catch (cleanup) { result.reason = `${result.reason ? `${result.reason}; ` : ""}cleanup failed: ${cleanup.message}`; }
    }
    if (focused) {
      try { await runner.focus(null, 1000); } catch { /* the next call sets its own */ }
    }
    if (unpaused) {
      const failed = await resume(runner);
      if (failed) result.reason = `${result.reason ? `${result.reason}; ` : ""}resume failed: ${failed}`;
    }
  }
  return { ...result, elapsedMs: Math.round(performance.now() - started) };

  async function single() {
      // 1 selects flags (and closes the palette); it never touches the walk.
      await runner.input([["press", "1"]], ctx.budget());
      selected = true;
      await wait("flag tool", flagReady);
      // List sites round the tile, not the player, and measure roads to the trunk's end.
      if (near) focused = await ctx.focus({ near, to: connectTo ? [connectTo] : [] }, `flag sites near ${near}`, flagReady);
      if (create && !focused) throw new Error("--new needs window.roadfolk.focus: rebuild and reload the game (?agent)");
      const tried = new Set();
      if (prefer && !same(candidates(ctx.state, tried)[0]?.tile, prefer)) {
        // The player may stand on the planned tile: step onto the flag it links to and list again.
        await runner.walk(connectTo, false, ctx.budget(20000));
        await wait("flag sites", flagReady);
        if (!same(candidates(ctx.state, tried)[0]?.tile, prefer)) {
          throw new Error(`Planned hub ${prefer} isn't an open flag site with a road to ${connectTo}: the map differs from podPlan, so stop`);
        }
      }
      let site = candidates(ctx.state, tried)[0];
      if (near && !focused && !create && (!site || hexDistance(site.tile, near) > 2)) {
        // An older build lists sites round the player only: walk towards the tile and look again.
        await runner.walk(near, false, ctx.budget(20000), 2);
        await wait("flag sites", flagReady);
        site = candidates(ctx.state, tried)[0];
      }
      if (!site && busiest) {
        // Sites are listed only within 12 steps: walk towards the busiest flag and look again.
        const busy = ctx.state.congestion[0];
        await runner.walk(busy.tile, false, ctx.budget(14000), 3);
        await wait("flag sites", flagReady);
        site = candidates(ctx.state, tried)[0];
      }
      if (!site) {
        throw new Error(create ? `No open flag site near ${near}${connectTo ? ` with a road path to ${connectTo}` : ""}`
          : busiest ? "No reachable split site on a road at a congested flag" : "No reachable flag site on a road nearby");
      }
      await attempts(site, tried);
      result.flag = result.site;
      if (pod) result.planned = same(result.flag, prefer);
      if (near) result.distanceToNear = hexDistance(result.site, near);
      if (create) {
        result.free = site.free;
        if (connectTo) {
          ctx.extend(30000);
          result.roadLen = await drawRoad(ctx, result.site, connectTo);
          result.connectedTo = connectTo;
          if (split) Object.assign(result, await splitRoad(ctx, result.site, connectTo));
        }
      }
  }

  async function attempts(site, tried) {
    // A new flag adds a flag and no segment; a split adds one of each.
    const done = before => s => s.roads.flags === before.flags + 1 && s.roads.segments === before.segments + (create ? 0 : 1);
    const listed = s => (create ? s.openSites : s.sites)?.some(x => same(x.tile, site.tile));
    let views = 0;
    const from = site.stand;
    for (;;) {
      Object.assign(result, { site: site.tile, stand: site.stand, road: site.road ?? null });
      tried.add(key(site.tile));
      clicked = false;
      try {
        await ctx.aim(site, "flag");
        // Another flag nearby, or the road moved: a legal off-road flag would split nothing.
        if (!listed(ctx.state)) throw new Error(`No longer a ${create ? "free flag spot" : "road split"} at ${site.tile}`);
        const before = ctx.state.roads;
        clicked = true;
        await runner.input(click, ctx.budget());
        await wait(`flag at ${site.tile}`, s => done(before)(s) || (same(s.hover, site.tile) && !s.hoverLegal));
        if (!done(before)(ctx.state)) {
          throw new Error(create ? `Flag at ${site.tile} not placed (flags ${before.flags} → ${ctx.state.roads.flags})`
            : `Flag at ${site.tile} did not split a road (flags ${before.flags} → ${ctx.state.roads.flags})`);
        }
        result.flags = ctx.state.roads.flags;
        result.segments = ctx.state.roads.segments;
        return;
      } catch (error) {
        // Only the planned hub was trialled headlessly: never swap in another tile for it.
        const planned = same(site.tile, prefer);
        if (planned ? views >= 2 : tried.size >= 3) throw error;
        await wait("updated flag sites", flagReady);
        // Never click twice on one ambiguous attempt; a missing split after a click is final.
        if (clicked) throw error;
        const next = planned ? listed(ctx.state) && site : candidates(ctx.state, tried)[0];
        if (!next) throw error;
        (result.retries ??= []).push({ tile: site.tile, reason: error.message });
        site = next;
        if (planned && from) {
          // A missed hover: let the game pick a stand from the tile's far side, then a third side.
          views++;
          await runner.walk(turnAbout(site.tile, from, views === 1 ? 3 : 2), false, ctx.budget(20000), 2);
          await wait("updated flag sites", flagReady);
          site = (create ? ctx.state.openSites : ctx.state.sites)?.find(s => same(s.tile, site.tile));
          if (!site) throw error;
        } else if (planned) {
          views++;
        }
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
