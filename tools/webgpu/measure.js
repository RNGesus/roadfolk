// Pin the offline workload independently of the smaller live play catalogue.
export const CATALOGUE = { models: 96, poses: 152 };

// Exclude the first frame from gap statistics. Do not trim slow samples.
export function summarize(values) {
  if (!values.length) return null;
  const sorted = values.slice().sort((a, b) => a - b);
  const p = q => sorted[Math.ceil(sorted.length * q) - 1];
  return { n: values.length, p50: p(0.5), p95: p(0.95), p99: p(0.99), max: sorted.at(-1),
    over25: values.filter(g => g > 25).length, over33: values.filter(g => g > 1000 / 30).length,
    fps: 1000 * values.length / values.reduce((a, b) => a + b, 0) };
}

export function identity(platform, backend) {
  if (platform.backend !== backend) throw Error("Renderer fallback");
  const driver = platform.bakeDriver;
  if (!driver) throw Error("Unidentified renderer");
  const software = /llvmpipe|softpipe|swrast|swiftshader|lavapipe|software|basic render/i;
  if (software.test(JSON.stringify(driver.text ?? driver))) throw Error("Software rendering");
  if (backend === "webgpu") {
    if (driver[4] !== false || !driver[0] || !driver[1]) throw Error("Fallback adapter");
  } else if (driver.software || !driver.identified) throw Error("No hardware GL");
  return driver;
}

export function counts(e, id, ptr) {
  if (!e.roadfolk_loading(id, ptr, 6)) throw Error("No game counters");
  const [models, wanted, figures, jobs, foot, pending] = new Uint32Array(e.memory.buffer, ptr, 6);
  return { models, wanted, figures, jobs, foot, pending };
}
