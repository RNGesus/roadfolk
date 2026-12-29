// Node 22+. Sample an open ?agent session into a CSV once a second, or report on such a CSV. Goal
// trials run it in the background instead of writing their own sampler. Two modes:
//
// Buildings (the default): one building kind, e.g. the bread chain's Bakeries.
//   node tools/sample.mjs --session NAME [--kind Bakery] [--count 2] [--ware Bread] [--out target/steer/bread.csv] [--interval 1000]
//   node tools/sample.mjs --report target/steer/bread.csv [--need 6000]
//
// Player (`--track player`): where the walker is, what it faces and which region it is in, plus
// the map's regions and ruins in a sidecar (`explore.landmarks.json` next to `explore.csv`).
//   node tools/sample.mjs --session NAME --track player [--out target/steer/explore.csv] [--interval 1000]
//   node tools/sample.mjs --report target/steer/explore.csv [--stall 3]
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { readState } from "./game-state.mjs";

const cell = v => {
  if (v === undefined || v === null) return "";
  const s = typeof v === "object" ? JSON.stringify(v) : String(v);
  return /[",\n]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s;
};

export function header(count, ware) {
  const per = Array.from({ length: count }, (_, i) => [`b${i + 1}_tile`, `b${i + 1}_status`, `b${i + 1}_reason`, `b${i + 1}_inputs`]);
  return ["tick", "mode", "paused", "speed", ...per.flat(), `produced_${ware}`];
}

/** One CSV row: the first `count` connected buildings of `kind` (by tile order in `buildings`). */
export function row(state, kind, count, ware) {
  const found = (state.buildings ?? []).filter(b => b.kind === kind && b.connected !== false);
  const per = Array.from({ length: count }, (_, i) => found[i] ? [found[i].tile?.join(":"), found[i].status, found[i].reason, found[i].inputs] : ["", "", "", ""]);
  return [state.tick, state.mode, state.paused, state.speed, ...per.flat(), state.produced?.[ware] ?? 0];
}

/** Parse a CSV written by this tool (quoted cells allowed). */
export function parse(text) {
  const lines = text.trim().split("\n");
  const split = line => {
    const out = [];
    let cur = "", quoted = false;
    for (let i = 0; i < line.length; i++) {
      const c = line[i];
      if (quoted) {
        if (c === '"' && line[i + 1] === '"') { cur += '"'; i++; }
        else if (c === '"') quoted = false;
        else cur += c;
      } else if (c === '"') quoted = true;
      else if (c === ",") { out.push(cur); cur = ""; }
      else cur += c;
    }
    out.push(cur);
    return out;
  };
  const names = split(lines[0]);
  return lines.slice(1).map(l => Object.fromEntries(split(l).map((v, i) => [names[i], v])));
}

/**
 * The longest stretches in sampled rows. `strict`: every building `working` in a walk sample with
 * the game unpaused. `unpaused`: no building `paused` and the game unpaused (`idle` between two
 * cycles counts as running). Each gives start and end ticks, the span and the produced rise.
 */
export function report(rows, need = 6000) {
  const count = Object.keys(rows[0] ?? {}).filter(k => /^b\d+_status$/.test(k)).length;
  const ware = Object.keys(rows[0] ?? {}).find(k => k.startsWith("produced_"));
  const statuses = r => Array.from({ length: count }, (_, i) => r[`b${i + 1}_status`]);
  const full = r => statuses(r).every(s => s);
  const best = ok => {
    let top = null, start = null;
    for (const r of rows) {
      if (full(r) && ok(r)) {
        start ??= r;
        const span = Number(r.tick) - Number(start.tick);
        if (!top || span > top.span) top = { from: Number(start.tick), to: Number(r.tick), span, rise: Number(r[ware]) - Number(start[ware]) };
      } else start = null;
    }
    return top && { ...top, pass: top.span >= need };
  };
  const strict = best(r => r.paused === "false" && r.mode === "walk" && statuses(r).every(s => s === "working"));
  const unpaused = best(r => r.paused === "false" && !statuses(r).includes("paused"));
  const modes = {};
  for (const r of rows) modes[r.mode] = (modes[r.mode] ?? 0) + 1;
  return { rows: rows.length, buildings: count, ware: ware?.slice("produced_".length), need, strict, unpaused, modes };
}

// Player tracking. `ms` is wall-clock time since the tracker started: walking goes on while the
// game is paused, so ticks alone can't time a stall.
export const TRACK_HEADER = ["ms", "tick", "mode", "paused", "speed", "tile", "region", "notice", "facing", "facing_ruin",
  "near_ruin", "walking", "heading"];

const axial = ([col, row]) => [col - (row - (row & 1)) / 2, row];
const steps = (a, b) => {
  const [q0, r0] = axial(a), [q1, r1] = axial(b);
  return (Math.abs(q0 - q1) + Math.abs(r0 - r1) + Math.abs(q0 - q1 + r0 - r1)) / 2;
};
/** A ruin counts as reached with the player within its radius + 2 steps of its centre. */
const REACH_STEPS = 2;

/** One tracker row; `near_ruin` is the first ruin reached from the player's tile. */
export function trackRow(state, ms) {
  const p = state.player ?? {};
  const near = p.tile ? (state.ruins ?? []).findIndex(r => steps(p.tile, r.tile) <= r.radius + REACH_STEPS) : -1;
  const tile = t => t ? t.join(":") : "";
  return [Math.round(ms), state.tick, state.mode, state.paused, state.speed, tile(p.tile), p.region, p.notice, tile(p.facing),
    p.facingRuin, near >= 0 ? near : "", p.walking, p.heading === undefined ? "" : Number(p.heading).toFixed(3)];
}

/** The sidecar: the map's regions and ruins as the snapshot lists them, without walk views. */
export function landmarks(state) {
  return {
    seed: state.seed,
    regions: (state.regions ?? []).map(({ id, kind, name }) => ({ id, kind, name })),
    ruins: (state.ruins ?? []).map(({ kind, title, tile, radius, region }) => ({ kind, title, tile, radius, region })),
  };
}

export const sidecar = out => out.replace(/(\.csv)?$/, ".landmarks.json");

/**
 * The explorer report: regions entered (first tick, in order), ruins reached (player within
 * radius + 2 steps) and looked at (`facing` on the ruin), each with its first tick, and stalls:
 * runs of samples on one tile in walk mode during which a movement key was held for at least
 * `stall` seconds (from the first to the last sample that saw it held). Sail samples appear only
 * in `modes`: they earn no credit and fail `pass`. `pass` needs every region entered, every ruin
 * both reached and looked at, and no sail samples.
 */
export function trackReport(rows, marks = { regions: [], ruins: [] }, stall = 3) {
  const walk = rows.filter(r => r.mode === "walk");
  const regions = new Map(), reached = new Map(), looked = new Map();
  const first = (map, key, r) => { if (key !== "" && key !== undefined && !map.has(Number(key))) map.set(Number(key), r); };
  for (const r of walk) {
    first(regions, r.region, r);
    first(reached, r.near_ruin, r);
    first(looked, r.facing_ruin, r);
  }
  const at = r => r && { tick: Number(r.tick), ms: Number(r.ms) };
  const regionCount = Math.max(marks.regions.length, ...[...regions.keys()].map(k => k + 1), 0);
  const ruinCount = Math.max(marks.ruins.length, ...[...reached.keys(), ...looked.keys()].map(k => k + 1), 0);
  const entered = [...regions].map(([id, r]) => ({ id, name: marks.regions[id]?.name, ...at(r) }));
  const missing = Array.from({ length: regionCount }, (_, id) => id).filter(id => !regions.has(id))
    .map(id => ({ id, name: marks.regions[id]?.name }));
  const ruins = Array.from({ length: ruinCount }, (_, i) => ({ index: i, title: marks.ruins[i]?.title,
    reached: at(reached.get(i)) ?? null, lookedAt: at(looked.get(i)) ?? null }));
  // Stalls: one tile, walk mode, a movement key held.
  const stalls = [];
  let run = [];
  const close = () => {
    const held = run.filter(r => r.walking === "true");
    if (held.length >= 2) {
      const seconds = (Number(held.at(-1).ms) - Number(held[0].ms)) / 1000;
      if (seconds >= stall) stalls.push({ tile: run[0].tile.split(":").map(Number), from: at(held[0]), to: at(held.at(-1)), seconds });
    }
    run = [];
  };
  for (const r of rows) {
    if (r.mode !== "walk" || (run.length && r.tile !== run[0].tile)) close();
    if (r.mode === "walk") run.push(r);
  }
  close();
  stalls.sort((a, b) => b.seconds - a.seconds);
  const modes = {};
  for (const r of rows) modes[r.mode] = (modes[r.mode] ?? 0) + 1;
  const sailed = (modes.sail ?? 0) > 0;
  const pass = !sailed && regionCount > 0 && missing.length === 0 && ruins.every(r => r.reached && r.lookedAt);
  return {
    rows: rows.length, seconds: rows.length ? (Number(rows.at(-1).ms) - Number(rows[0].ms)) / 1000 : 0, modes,
    regions: { total: regionCount, entered, missing },
    ruins: { total: ruinCount, reached: ruins.filter(r => r.reached).length, lookedAt: ruins.filter(r => r.lookedAt).length, list: ruins },
    stalls: { over: stall, count: stalls.length, longest: stalls[0] ?? null, list: stalls.slice(0, 5) },
    pass,
  };
}

async function sample({ session, kind, count, ware, out, interval, track }, run = readState) {
  const player = track === "player";
  if (!existsSync(out)) writeFileSync(out, (player ? TRACK_HEADER : header(count, ware)).join(",") + "\n");
  let stop = false, marked = existsSync(sidecar(out));
  const begun = performance.now();
  for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => { stop = true; });
  while (!stop) {
    const started = performance.now();
    try {
      const state = run(session, 5000);
      if (state && player) {
        if (!marked && state.regions?.length) {
          writeFileSync(sidecar(out), JSON.stringify(landmarks(state)) + "\n");
          marked = true;
        }
        appendFileSync(out, trackRow(state, started - begun).map(cell).join(",") + "\n");
      } else if (state) appendFileSync(out, row(state, kind, count, ware).map(cell).join(",") + "\n");
    } catch (error) {
      process.stderr.write(`${new Date().toISOString()} ${error.message.split("\n")[0]}\n`);
    }
    await delay(Math.max(100, interval - (performance.now() - started)));
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { values } = parseArgs({ options: {
    session: { type: "string" }, kind: { type: "string", default: "Bakery" }, count: { type: "string", default: "2" },
    ware: { type: "string", default: "Bread" }, out: { type: "string" },
    interval: { type: "string", default: "1000" }, report: { type: "string" }, need: { type: "string", default: "6000" },
    track: { type: "string" }, stall: { type: "string", default: "3" },
  } });
  try {
    const usage = "Usage: node tools/sample.mjs --session NAME [--kind K --count N --ware W | --track player] [--out CSV --interval ms] | --report CSV [--need ticks | --stall s]";
    if (values.report) {
      const rows = parse(readFileSync(values.report, "utf8"));
      if (rows.length && "near_ruin" in rows[0]) {
        const marks = existsSync(sidecar(values.report)) ? JSON.parse(readFileSync(sidecar(values.report), "utf8")) : undefined;
        console.log(JSON.stringify(trackReport(rows, marks, Number(values.stall))));
      } else console.log(JSON.stringify(report(rows, Number(values.need))));
    } else {
      if (!values.session || (values.track !== undefined && values.track !== "player")) throw new Error(usage);
      const out = values.out ?? (values.track ? "target/steer/explore.csv" : "target/steer/bread.csv");
      await sample({ ...values, out, count: Number(values.count), interval: Number(values.interval) });
    }
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
