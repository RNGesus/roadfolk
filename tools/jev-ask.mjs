// Pipe sanitized game-state JSON to: node tools/jev-ask.mjs QUESTION TRUE_CRITERION FALSE_CRITERION
import { json } from "node:stream/consumers";
import { askJev } from "./jev.mjs";

async function main() {
  const args = process.argv.slice(2);
  if (args.length !== 3 || args.some((s) => !s.trim())) return { status: "unavailable" };
  const [instructions, yes, no] = args;
  const state = await json(process.stdin);
  if (!state || typeof state !== "object") return { status: "unavailable" };
  return askJev(state, "check", { instructions, criteria: { true: yes, false: no } });
}

console.log(JSON.stringify(await main().catch(() => ({ status: "unavailable" }))));
