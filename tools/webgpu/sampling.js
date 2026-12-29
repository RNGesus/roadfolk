// Force the two neighbouring grain stages through the real, staged GL
// baker without changing game time or adding a switch to the shipped game.
export function fieldSchedule(env, schedule) {
  const update = env.rf_texture_update, read = env.rf_target_read_raw;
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
  env.rf_target_read_raw = (id, x, y, w, h, p, n) => {
    // The 2x colour and part reads precede one final assembly step.
    // Grant enough time for either just 35, or both 35 and 36.
    if (w === 302 && h === 220) limit = calls + (schedule === "split" ? 1 : 12);
    if (w === 280 && h === 260) limit = calls + 1;
    return read(id, x, y, w, h, p, n);
  };
  env.rf_texture_update = (id, x, y, w, h, ...rest) => {
    if (w === 167 && h === 126) uploads[35] = frame;
    if (w === 156 && h === 146) uploads[36] = frame;
    return update(id, x, y, w, h, ...rest);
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
