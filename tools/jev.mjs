import { access, readFile, realpath } from "node:fs/promises";
import { delimiter, dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const PROVIDER = "opencode-go";
const MODEL = "jev-1.14";
const ENDPOINT = "https://opencode.ai/inference/go/systemone/v1/systemone";

// A fresh SDK runtime reuses the configured login without extracting or printing its key.
async function installedPiRuntime(signal) {
  let entry = process.env.ROADFOLK_PI_SDK;
  if (!entry) {
    const packageName = "@earendil-works/pi-coding-agent";
    for (const directory of (process.env.PATH ?? "").split(delimiter).filter(Boolean)) {
      const bin = join(directory, "pi");
      try {
        await access(bin);
        const realBin = await realpath(bin);
        const roots = [join(directory, "..", packageName), join(dirname(realBin), "..")];
        for (const root of roots) {
          const manifest = await readFile(join(root, "package.json"), "utf8").catch(() => null);
          if (manifest && JSON.parse(manifest).name === packageName) {
            entry = join(root, "dist/index.js");
            break;
          }
        }
      } catch {
        // Binary or SDK layout not available here; try the next PATH entry.
      }
      if (entry) break;
    }
  }
  if (!entry) return;
  const { ModelRuntime } = await import(pathToFileURL(resolve(entry)).href);
  return ModelRuntime.create({ modelsPath: null, refreshOnCreate: false, signal });
}

async function callJev(state, id, question, signal, piRegistry) {
  const key = process.env.OPENCODE_API_KEY;
  if (key && !piRegistry) {
    const response = await fetch(ENDPOINT, {
      method: "POST",
      redirect: "error",
      headers: { authorization: `Bearer ${key}`, "content-type": "application/json" },
      body: JSON.stringify({ model: MODEL, state, questions: { [id]: { ...question, type: "noul" } } }),
      signal,
    });
    if (!response.ok) return;
    const answer = (await response.json()).answers?.[id];
    return answer?.type === "noul" ? answer.noul : undefined;
  }

  const registry = piRegistry ?? await installedPiRuntime(signal);
  if (!registry) return;
  const model = piRegistry
    ? registry.findOfType("classifier", PROVIDER, MODEL)
    : registry.getModelOfType("classifier", PROVIDER, MODEL);
  if (!model) return;
  try {
    const result = await registry.classify(model, {
      state,
      questions: { [id]: { ...question, type: "bool" } },
    }, { signal });
    const answer = result.stopReason === "stop" ? result.answers?.[id] : undefined;
    return answer?.type === "bool" ? answer.probability : undefined;
  } finally {
    if (!piRegistry) await registry.settleCredentialWrites();
  }
}

export async function askJev(state, id, question, { signal, piRegistry } = {}) {
  if (signal?.aborted) return { status: "unavailable" };
  const deadline = AbortSignal.timeout(8000);
  try {
    const p = await callJev(state, id, question, signal ? AbortSignal.any([signal, deadline]) : deadline, piRegistry);
    if (typeof p === "number" && p >= 0 && p <= 1) return { status: "advisory", p };
  } catch {
    // Never echo provider errors on an unavailable advisory check.
  }
  return { status: "unavailable" };
}
