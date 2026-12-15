// Node 22+. Sample one building kind from an open ?agent session into a CSV, or report the best
// stretch in such a CSV. Goal trials run it in the background instead of writing their own sampler.
//
//   node tools/sample.mjs --session NAME [--kind Bakery] [--count 2] [--ware Bread] [--out target/steer/bread.csv] [--interval 1000]
//   node tools/sample.mjs --report target/steer/bread.csv [--need 6000]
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

async function sample({ session, kind, count, ware, out, interval }, run = readState) {
  if (!existsSync(out)) writeFileSync(out, header(count, ware).join(",") + "\n");
  let stop = false;
  for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => { stop = true; });
  while (!stop) {
    const started = performance.now();
    try {
      const state = run(session, 5000);
      if (state) appendFileSync(out, row(state, kind, count, ware).map(cell).join(",") + "\n");
    } catch (error) {
      process.stderr.write(`${new Date().toISOString()} ${error.message.split("\n")[0]}\n`);
    }
    await delay(Math.max(100, interval - (performance.now() - started)));
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { values } = parseArgs({ options: {
    session: { type: "string" }, kind: { type: "string", default: "Bakery" }, count: { type: "string", default: "2" },
    ware: { type: "string", default: "Bread" }, out: { type: "string", default: "target/steer/bread.csv" },
    interval: { type: "string", default: "1000" }, report: { type: "string" }, need: { type: "string", default: "6000" },
  } });
  try {
    if (values.report) {
      console.log(JSON.stringify(report(parse(readFileSync(values.report, "utf8")), Number(values.need))));
    } else {
      if (!values.session) throw new Error("Usage: node tools/sample.mjs --session NAME [--kind K --count N --ware W --out CSV --interval ms] | --report CSV [--need ticks]");
      await sample({ ...values, count: Number(values.count), interval: Number(values.interval) });
    }
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
