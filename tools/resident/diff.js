// Diagnostic only. Match pose order AND key; compare the actual bytes fed back to Wasm.
function stats() {
  return {pixels: 0, covered: 0, changed: 0, coveredChanged: 0, channels: [0,0,0,0], max: 0, over8: 0, absolute: 0};
}
function diff(a, b, totals) {
  if (a.length !== b.length) throw Error('Image size mismatch');
  totals.pixels += a.length / 4;
  let large = 0;
  for (let i = 0; i < a.length; i += 4) {
    let peak = 0;
    for (let c = 0; c < 4; c++) {
      const d = Math.abs(a[i+c] - b[i+c]);
      if (d) totals.channels[c]++;
      peak = Math.max(peak, d);
      totals.absolute += d;
    }
    if (a[i+3] || b[i+3]) {
      totals.covered++;
      if (peak) totals.coveredChanged++;
    }
    if (peak) totals.changed++;
    if (peak > 8) large++;
    totals.max = Math.max(totals.max, peak);
  }
  totals.over8 += large;
  return large;
}
function strip({key, w, h, a, b}) {
  const canvas = document.createElement('canvas');
  canvas.width = 3*w;
  canvas.height = h;
  const ctx = canvas.getContext('2d');
  const delta = new Uint8ClampedArray(a.length);
  for (let i = 0; i < delta.length; i += 4) {
    for (let c = i; c < i+3; c++) delta[c] = 8 * Math.abs(a[c] - b[c]);
    if (a[i+3] !== b[i+3]) delta[i] = delta[i+2] = 255;
    delta[i+3] = 255;
  }
  for (const [x, bytes] of [a, b, delta].entries()) {
    ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes), w), x*w, 0);
  }
  const title = document.createElement('p');
  title.textContent = key + ' — GL / GPU / 8× absolute RGB (alpha changes in magenta)';
  document.body.append(title, canvas);
}
// Verify the final sheets, not just the pixels immediately consumed after each dispatch.
async function verifySheets({device, sheets}, images) {
  const side = sheets[0].width;
  const staging = device.createBuffer({size: side*side*4, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST});
  let checked = 0;
  for (const [layer, texture] of sheets.entries()) {
    const encoder = device.createCommandEncoder();
    encoder.copyTextureToBuffer({texture}, {buffer: staging, bytesPerRow: side*4}, [side, side]);
    device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const actual = new Uint32Array(staging.getMappedRange());
    for (const {x, y, w, h, data} of images) {
      if (!data[layer].length) continue;
      const expected = new Uint32Array(data[layer].buffer);
      for (let j = -8; j < h+8; j++) {
        const row = Math.min(h-1, Math.max(j, 0)) * w;
        for (let i = -8; i < w+8; i++) {
          const src = row + Math.min(w-1, Math.max(i, 0));
          if (actual[(y+j)*side + x+i] !== expected[src]) throw Error(`Atlas ${layer} mismatch at ${x+i},${y+j}`);
          checked++;
        }
      }
    }
    staging.unmap();
  }
  staging.destroy();
  return checked;
}

export function sceneDiff(scene, a, b) {
  const visible = stats();
  diff(a, b, visible);
  strip({key: scene, w: 1280, h: 720, a, b});
  return visible;
}

export function comparison(reference) {
  const parts = stats(), colour = stats(), surface = stats();
  let poses = 0, invalidTags = 0, depthOverOne = 0, coverageMismatch = 0;
  const worst = [], images = [];
  const mismatch = {id: [0,0,0], tag: [0,0,0]};
  let wall;
  function wallMean(w, data) {
    const sum = [0,0,0];
    for (let y = 315; y < 395; y++) for (let x = 275; x < 309; x++) {
      for (let c = 0; c < 3; c++) sum[c] += data[4*(y*w+x)+c];
    }
    return sum.map(n => n / (34*80));
  }
  return {
    compare(key, pose, w, h, raw, rgba, map) {
      const [name, width, height, ids, a, s] = reference[poses] ?? [];
      if (!name || name !== key || width !== w || height !== h) throw Error(`Unmatched pose ${poses}: ${key}/${name}`);
      diff(ids, raw, parts);
      for (let i = 3; i < raw.length; i += 4) {
        const tag = raw[i];
        if (!!tag !== !!ids[i]) coverageMismatch++;
        const depth = Math.abs(255 * (raw[i-2] - ids[i-2]) + raw[i-1] - ids[i-1]);
        if (depth > 1) depthOverOne++;
        // Coverage transitions, same quantized depth (±1), other overlapping geometry.
        const group = !tag || !ids[i] ? 0 : depth <= 1 ? 1 : 2;
        if (raw[i-3] !== ids[i-3]) mismatch.id[group]++;
        if (tag !== ids[i]) mismatch.tag[group]++;
        if (tag !== 0 && tag !== 128 && (tag < 200 || tag > 249)) invalidTags++;
      }
      const large = diff(a, rgba, colour);
      diff(s, map, surface);
      const b = rgba.slice();
      if (key === 'ModelKey.Castle') {
        wall = [wallMean(w, a), wallMean(w, b)];
        strip({key, w, h, a, b});
      }
      images.push({...pose, data: [b, map.slice()]});
      worst.push({key, pose: poses++, w, h, large, a, b});
      worst.sort((x, y) => y.large - x.large);
      worst.length = Math.min(5, worst.length);
    },
    async summary(gpu) {
      if (!poses || poses !== reference.length) throw Error('Incomplete comparison');
      worst.filter(row => row.key !== 'ModelKey.Castle').forEach(strip);
      const atlasPixels = await verifySheets(gpu, images);
      return {poses, parts, mismatch, wall, invalidTags, depthOverOne, coverageMismatch, atlasPixels, colour, surface, worst: worst.map(({key, pose, large}) => ({key, pose, large}))};
    },
  };
}
