// Local lint for routine checks. Recognize direct shell commands without executing
// them or expanding variables, aliases, subshell strings or script contents.
import { readFileSync } from "node:fs";
import { normalize } from "node:path";
import { fileURLToPath } from "node:url";

const valueFlags = new Set([
  "--skip-tag", "--seed", "--seeds", "--fuzz", "--replay", "--trials", "--shrink-probes",
  "--engine", "--timeout", "--slowest", "--db", "--slot", "--color", "--format", "--self-profile-trace",
]);

const broadTargets = new Set([".", "$PWD", "pkg", "apps"]);

function focused(args) {
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (arg === "--failed") return true;
    if (arg === "-k" || arg === "--tag") {
      if (args[++i]?.trim()) return true;
    } else if (valueFlags.has(arg)) {
      i++; // e.g. --timeout 120 is not a target.
    } else if (/^(?:-k|--tag)=.+/.test(arg)) {
      return true;
    } else if (arg.trim() && !arg.startsWith("-")) {
      if (!broadTargets.has(normalize(arg).replace(/\/$/, ""))) return true;
    }
  }
  return false;
}

// Keep quoted arguments together, including separators in case names. Skip
// comments and redirection destinations so log files cannot count as targets.
function* commands(source) {
  const tokens = /#[^\n]*|[;&|()\n]|\d*(?:>>?|<)(?:&\d+)?|(?:[^\s;&|()<>"'\\]|\\.|"[^"]*"|'[^']*')+/g;
  let words = [];
  let redirect = false;
  for (const [raw] of source.replace(/\\\r?\n/g, "").matchAll(tokens)) {
    if (raw.startsWith("#")) continue;
    if (/^[;&|()\n]$/.test(raw)) {
      if (words.length) yield words;
      words = [];
      redirect = false;
    } else if (/^\d*[<>]/.test(raw)) {
      redirect = !/&\d+$/.test(raw);
    } else if (redirect) {
      redirect = false;
    } else {
      words.push(raw.replace(/'([^']*)'|"([^"]*)"|\\(.)/g, "$1$2$3"));
    }
  }
  if (words.length) yield words;
}

export function lintAgentCommands(source) {
  let bypass = false;
  for (const words of commands(source)) {
    if (words[0] === "unset" && words.includes("BLOOD_NO_VERDICT_CACHE")) bypass = false;
    const index = words.findIndex((word, i) => /(?:^|\/)blood(?:\.py)?$/.test(word) && words[i + 1] === "test");
    const prefix = index < 0 ? words : words.slice(0, index);
    const setting = prefix.findLast(word => word.startsWith("BLOOD_NO_VERDICT_CACHE="));
    const uncached = setting ? setting === "BLOOD_NO_VERDICT_CACHE=1" : bypass;
    if (words[0] === "export" || words.every(word => /^\w+=/.test(word))) bypass = uncached;
    if (index < 0 || ["echo", "printf", "rg", "grep"].includes(words[0])) continue;
    const args = words.slice(index + 2);
    if (args.includes("--help") || args.includes("--list")) continue;
    if (!focused(args)) return "Select a Blood package, test file, -k case or --tag. Reserve full suites for lead handoff.";
    if (uncached) return "Keep Blood verdict caching enabled for routine checks. Run fresh measurements separately.";
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const error = lintAgentCommands(readFileSync(0, "utf8"));
  if (error) {
    console.error(error);
    process.exitCode = 1;
  }
}
