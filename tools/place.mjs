// One first-person placement using only the ordinary palette, walking and clicks.
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { branchFlags, browser, click, controller, gateOf, hexDistance, key, move, nearer, resume, same } from "./steer.mjs";
import { drawRoad, splitRoad } from "./place-flag.mjs";
import { interruptSignal, parseTile } from "./walk-to.mjs";

export { browser, click, move, resume, same };

const USAGE = "Usage: node tools/place.mjs --session NAME KIND [--near COL,ROW] [--connect | --connect-to COL,ROW] [--spread N] [--split] [--no-pause]";

export function placeArgs(args) {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: {
    session: { type: "string" }, near: { type: "string" }, connect: { type: "boolean", default: false },
    "connect-to": { type: "string" }, spread: { type: "string" }, split: { type: "boolean", default: false },
    "no-pause": { type: "boolean", default: false },
  } });
  const near = parseTile(values.near), connectTo = parseTile(values["connect-to"]);
  const spread = values.spread === undefined ? 0 : Number(values.spread);
  if (!values.session || positionals.length !== 1 || !/^[A-Za-z]+$/.test(positionals[0]) ||
      (values.near !== undefined && !near) || (values["connect-to"] !== undefined && !connectTo) ||
      (values.connect && connectTo) || !Number.isInteger(spread) || spread < 0) {
    throw new Error(USAGE);
  }
  const options = { session: values.session, kind: positionals[0], near, connect: values.connect, pause: !values["no-pause"] };
  if (connectTo) options.connectTo = connectTo;
  if (spread) options.spread = spread;
  if (values.split) options.split = true;
  return options;
}

/**
 * `sites` in the order to try. `spread`: keep those at least that many steps from every `others`
 * tile (same-kind buildings) when any are. `connectTo`: only sites with a measured road (`roadLen`
 * and `linkTo`, from the focus) whose flag isn't the target itself; Farms by field room (12 free
 * tiles or more where any have it) and short even roads, other kinds by road length; then nearest
 * `near`. Without `connectTo`: nearest `near`, or as listed (nearest the player).
 */
export function rankSites(sites, { kind, near, connectTo, spread = 0, others = [] } = {}) {
  let list = sites ?? [];
  if (connectTo) {
    list = list.filter(s => s.roadLen !== undefined && !same(s.gate ?? gateOf(s.tile), connectTo));
  }
  if (spread) {
    const spaced = list.filter(s => others.every(o => hexDistance(s.tile, o) >= spread));
    if (spaced.length) list = spaced;
  }
  const byNear = near && nearer(near);
  const closer = (a, b) => byNear ? byNear(a.tile, b.tile) : 0;
  if (!connectTo) return near ? list.toSorted(closer) : list;
  if (kind === "Farm") {
    // A 3-step segment carries less than a 2-step one: odd roads cost a little.
    const score = s => s.roadLen * 2 + (s.roadLen % 2 ? 6 : 0) - Math.min(s.room ?? 0, 24) * 3;
    if (list.some(s => (s.room ?? 0) >= 12)) list = list.filter(s => (s.room ?? 0) >= 12);
    return list.toSorted((a, b) => score(a) - score(b) || closer(a, b));
  }
  return list.toSorted((a, b) => a.roadLen - b.roadLen || closer(a, b));
}

export async function place({ session, kind, near, connect, connectTo = null, spread = 0, split = false, pause = true, signal },
  runner = browser(session, signal)) {
  const ctx = controller(runner, { limit: 29000, signal, timeout: "Placement timed out" });
  const started = performance.now();
  const result = { kind, site: null, stand: null, connected: null, flag: null, connectedTo: null, roadLen: null, splits: [] };
  let controlling = false, clicked = false, unpaused = false, focused = false;
  const wait = (description, check) => ctx.wait(description, check);
  const building = s => s.buildings.find(b => b.kind === kind && same(b.tile, result.site));
  const others = () => (ctx.state.buildings ?? []).filter(b => b.kind === kind).map(b => b.tile);
  const ready = s => s.tool === kind && s.panel === "none" && Array.isArray(s.sites);
  const rank = (sites, tried = new Set()) => rankSites(sites?.filter(s => !tried.has(key(s.tile))),
    { kind, near, connectTo, spread, others: others() });
  function retry(tile, error) {
    (result.retries ??= []).push({ tile, reason: error.message });
  }
  async function chooseSite() {
    if (near || connectTo) {
      // List sites round the tile (not the player) and measure their roads to the target.
      focused = await ctx.focus({ near: near ?? connectTo, to: connectTo ? [connectTo] : [] }, `${kind} sites near ${near ?? connectTo}`, ready);
      if (connectTo && !focused) throw new Error("--connect-to needs window.roadfolk.focus: rebuild and reload the game (?agent)");
    }
    let site = rank(ctx.state.sites)[0];
    if (connectTo && !site) {
      // No room at the flag itself: join its branch (flags that reach the HQ through it).
      const branch = branchFlags(await runner.full(ctx.budget(5000)), connectTo).slice(0, 31);
      if (branch.length > 1) {
        await ctx.focus({ near: near ?? connectTo, to: branch }, `${kind} sites on the branch of ${connectTo}`, ready);
        site = rank(ctx.state.sites)[0];
        if (site) result.viaBranch = true;
      }
    }
    if (!site && near && !focused) {
      // An older build lists sites round the player only: walk towards the tile and look again.
      await runner.walk(near, false, ctx.budget(20000), 2);
      await wait(`${kind} sites`, ready);
      site = rank(ctx.state.sites)[0];
    } else if (site && near && !focused && hexDistance(site.tile, near) > 2) {
      await runner.walk(near, false, ctx.budget(20000), 2);
      await wait(`${kind} sites`, ready);
      site = rank(ctx.state.sites)[0] ?? site;
    }
    if (!site) {
      throw new Error(connectTo ? `No reachable ${kind} site near ${near ?? connectTo} with a road path to ${connectTo}`
        : `No reachable ${kind} site nearby`);
    }
    return site;
  }
  async function build(site) {
    const tried = new Set();
    for (;;) {
      result.site = site.tile;
      result.stand = site.stand;
      tried.add(key(site.tile));
      try {
        await ctx.aim(site, kind);
        if (building(ctx.state)) throw new Error(`${kind} already at ${site.tile}`);
        // Fields can cut off the road without making the footprint illegal.
        if (ctx.state.sites && !ctx.state.sites.some(s => same(s.tile, site.tile))) {
          throw new Error(`No longer a listed ${kind} site at ${site.tile}`);
        }
        clicked = true;
        await runner.input(click, ctx.budget());
        await wait(`${kind} at ${site.tile}`, s => building(s) ||
          (s.tool === kind && same(s.hover, site.tile) && !s.hoverLegal));
        if (building(ctx.state)) return site;
        throw new Error(`Illegal ${kind} at ${site.tile}: ${ctx.state.hoverReason}`);
      } catch (error) {
        if (tried.size >= 3) throw error;
        await wait("updated sites", () => true);
        // Never repeat an ambiguous click. Only a confirmed rejection is safe.
        if (clicked && building(ctx.state)) return site;
        if (ctx.state.tool !== kind || ctx.state.panel !== "none" ||
            (clicked && (!same(ctx.state.hover, site.tile) || ctx.state.hoverLegal))) throw error;
        const next = rank(ctx.state.sites, tried)[0];
        if (!next) throw error;
        retry(site.tile, error);
        clicked = false;
        site = next;
      }
    }
  }
  // Any linked flag: the nearest road target, else the second.
  async function link(gate) {
    const linked = s => !s.roads.start && building(s) && building(s).connected !== false;
    let target = ctx.state.roadTarget;
    if (!same(ctx.state.roads.start, gate) || !target) throw new Error(`No reachable linked flag from ${gate}`);
    for (let attempt = 0; ; attempt++) {
      try {
        await ctx.aim(target, "road");
        if (!same(ctx.state.roads.start, gate)) throw new Error(`Lost road start at ${gate}`);
        await runner.input(click, ctx.budget());
        await wait(`connection from ${gate}`, linked);
        return target.tile;
      } catch (error) {
        if (attempt) throw error;
        await wait("updated flags", () => true);
        if (linked(ctx.state)) return null;
        const next = [ctx.state.roadTarget, ctx.state.roadFallback].find(t => t && !same(t.tile, target.tile));
        if (!next || !same(ctx.state.roads.start, gate)) throw error;
        retry(target.tile, error);
        target = next;
      }
    }
  }
  try {
    await wait("walk", () => true);
    // At ×16 farmers sow fields faster than a walk to the stand: hold the world still.
    unpaused = pause && ctx.state.paused === false;
    if (unpaused) {
      await runner.input([["press", "Space"]], ctx.budget());
      await wait("pause", s => s.paused);
      result.pausedForCall = true;
    }
    controlling = true;
    if (ctx.state.panel !== "palette") {
      await runner.input([["press", "b"]], ctx.budget());
      await wait("build palette", s => s.panel === "palette");
    }
    if (!Object.hasOwn(ctx.state.buildTargets ?? {}, kind)) throw new Error(`No palette entry for ${kind}`);
    await runner.input([move(ctx.state.buildTargets[kind]), ...click], ctx.budget());
    await wait(`${kind} selection`, ready);
    const site = await build(await chooseSite());
    const gate = gateOf(result.site);
    result.flag = gate;
    if (near) result.distanceToNear = hexDistance(result.site, near);
    result.connected = building(ctx.state).connected !== false;
    if (connectTo) {
      // The road the site was measured with: to the target, or to a flag on its branch.
      result.connectedTo = site.linkTo;
      ctx.extend(30000);
      if (result.connected) result.roadLen = 0; // its flag split a road between those flags
      else {
        result.roadLen = await drawRoad(ctx, gate, site.linkTo);
        result.connected = true;
      }
      if (split && result.roadLen > 3) Object.assign(result, await splitRoad(ctx, gate, site.linkTo));
    } else if (connect && !result.connected) {
      result.connectedTo = await link(gate);
      result.connected = true;
    }
  } catch (error) {
    result.reason = error.message;
    if (error.splits) result.splits = error.splits;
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
  if (focused) {
    try { await runner.focus(null, 1000); } catch { /* the next call sets its own */ }
  }
  if (unpaused) {
    const failed = await resume(runner);
    if (failed) result.reason = `${result.reason ? `${result.reason}; ` : ""}resume failed: ${failed}`;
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
