// Force the two neighbouring grain stages through the staged WebGPU
// baker without changing game time or adding a switch to the shipped game.
export function fieldSchedule(env, schedule) {
  const pose = env.rf_wgpu_pose, file = env.rf_wgpu_file, stages = new Map();
  const uploads = {};
  let frame = 0, calls, limit;
  function reset() {
    // The host's timestamp, Session.frame's clock and Studio.work's start
    // precede the per-step budget checks. No sprite cache in this test.
    calls = 0;
    limit = 3 + (schedule === "wide" ? 64 : 12);
  }
  reset();
  env.rf_now_ns = () => ++calls <= limit ? 1000000000n : 1020000000n;
  // The half-grown and the tall field (not the ripe one), baked one after the other and known by
  // the size of their sprites: update these with the models.
  env.rf_wgpu_pose = (lit, parts, w, h, ...rest) => {
    const id = pose(lit, parts, w, h, ...rest);
    // Each pose precedes a final assembly step. Grant enough time
    // for either just 35, or both 35 and 36, before filing this frame.
    if (w === 151 && h === 110) {
      stages.set(id, 35);
      limit = calls + (schedule === "split" ? 1 : 12);
    }
    if (w === 135 && h === 125) {
      stages.set(id, 36);
      limit = calls + 1;
    }
    return id;
  };
  env.rf_wgpu_file = (id, ...rest) => {
    if (stages.has(id)) uploads[stages.get(id)] ??= frame;
    return file(id, ...rest);
  };
  return {
    next() { frame++; reset(); },
    finish() {
      if (!uploads[35] || !uploads[36] || (uploads[35] === uploads[36]) !== (schedule !== "split"))
        throw Error("Did not exercise the requested grain schedule: " + JSON.stringify(uploads));
      return { schedule, uploads };
    },
  };
}
