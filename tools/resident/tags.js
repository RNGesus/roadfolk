// Diagnostic for the actual pipeline, not a stand-in fragment shader. Each cell covers
// four samples of the parts target. Draw an occluded copy last; also check the Y flip.
export async function checkTags(gpu) {
  const w = 255, h = 53;
  const params = new Float32Array(524);
  params.set([w, h, 1, 0, 0, 0, 1, 1]);
  for (let m = 0; m < 26; m++) {
    for (let i = 0; i < 4; i++) params[12 + 16*m + i*5] = 1;
  }
  const vertices = new Uint8Array(w*h*2*4*40);
  const floats = new Float32Array(vertices.buffer);
  const indices = new Uint32Array(w*h*2*6);
  let cell = 0;
  for (const behind of [false, true]) {
    for (let y = 0; y < h; y++) {
      const kind = y === 50 ? 9 : y === 51 ? 25 : y === 52 ? 23 : y >= 45 ? 24 : Math.floor(y / 5);
      for (let x = 0; x < w; x++, cell++) {
        const v = cell * 4;
        for (let j = 0; j < 4; j++) {
          const i = (v + j) * 10;
          floats.set([(x + (j % 2)) * 2 / w - 1, (y + (j >> 1)) * 2 / h - 1, behind ? 0.5 : -0.5], i);
          vertices.set([120, 90, 60, behind ? 0 : x+1], i*4 + 20);
          floats.set([0, (y % 5 - 2) * 0.5, 1, kind], i+6);
        }
        indices.set([v, v+1, v+2, v+2, v+1, v+3], cell * 6);
      }
    }
  }
  const pose = gpu.submit({vertices, indices}, params);
  const map = new Uint8Array(w*h*4);
  await gpu.collect(pose, new Uint8Array(map.length), map, (_, __, raw) => {
    for (let y = 0; y < h; y++) {
      const tag = y === 50 ? 128 : y === 51 ? 211 : y === 52 ? 242 : 200 + y;
      const grain = Math.floor((tag - 200) / 5);
      for (let x = 0; x < w; x++) {
        for (let j = 0; j < 4; j++) {
          const i = ((y*2 + (j >> 1))*w*2 + x*2 + j%2) * 4;
          if (raw[i] !== x+1 || raw[i+1] !== 63 || raw[i+2] !== 191 || raw[i+3] !== tag) {
            throw Error(`Parts fixture failed at ${x},${y}: ${raw.slice(i, i+4)}`);
          }
        }
        const i = ((h-1-y)*w + x) * 4;
        const green = [0,110,255,255,110,0,0,0,0,0][grain];
        const expected = tag === 128 ? [0,0,0,0] : [y%5 * 63, green, grain === 9 ? 255 : 0, grain === 6 ? 0 : 255];
        if (expected.some((value, c) => value !== map[i+c])) throw Error(`Surface fixture failed at ${x},${y}`);
      }
    }
  });
  return w*h*4;
}
