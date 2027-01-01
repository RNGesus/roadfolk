// Render walk_colours.txt with the browser's walk shader, a pixel per row. The native shader
// renders the same rows in apps/native/trail_tests.blood.
import { view } from "../web/gpu/programs.js";

const SUN = [-0.2474874, -0.4596194, 0.85]; // walk.SUN
const THIN = 10; // live3d.WALK_THIN

async function text(path) {
  const response = await fetch(path);
  if (!response.ok) throw Error("Loading " + path + " failed: " + response.status);
  return response.text();
}

export async function checkColours(device) {
  const [table, walk, materials] = await Promise.all(
    ["walk_colours.txt", "../web/gpu/walk.wgsl", "../web/gpu/materials.wgsl"].map(text));
  const rows = table.split("\n").filter(line => line && line[0] !== "#").map(line => {
    const [name, r, g, b, side, ...rest] = line.trim().split(/\s+/);
    const n = rest.map(Number);
    return { name: name + " " + side + " " + n.slice(0, 3), rgb: [r, g, b].map(Number), side, day: n.slice(0, 3), want: n.slice(3) };
  });
  const module = device.createShaderModule({ code: walk + "\n" + materials });
  const visibility = GPUShaderStage.FRAGMENT;
  const entries = [{ binding: 0, visibility: visibility | GPUShaderStage.VERTEX, buffer: {} }];
  for (const binding of [1, 3, 5]) entries.push({ binding, visibility, texture: {} }, { binding: binding + 1, visibility, sampler: {} });
  const layout = device.createBindGroupLayout({ entries });
  const pipeline = device.createRenderPipeline({
    layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }),
    vertex: { module, entryPoint: "walkVertex", buffers: [{ arrayStride: 40, attributes: [
      { shaderLocation: 0, offset: 0, format: "float32x3" }, { shaderLocation: 1, offset: 12, format: "float32x2" },
      { shaderLocation: 2, offset: 20, format: "uint8x4" }, { shaderLocation: 3, offset: 24, format: "float32x4" },
    ] }] },
    fragment: { module, entryPoint: "walk", targets: [{ format: "rgba8unorm" }] },
  });
  const white = device.createTexture({ size: [1, 1], format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
  device.queue.writeTexture({ texture: white }, new Uint8Array(4).fill(255), {}, [1, 1]);
  const sampler = device.createSampler();
  const target = device.createTexture({ size: [1, 1], format: "rgba8unorm", usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
  const read = device.createBuffer({ size: 256 * rows.length, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
  const length = Math.hypot(...SUN), sun = SUN.map(x => x / length);
  const commands = device.createCommandEncoder();
  function buffer(data, usage) {
    const made = device.createBuffer({ size: data.byteLength, usage: usage | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(made, 0, data);
    return made;
  }
  rows.forEach((row, i) => {
    const uniforms = new Float32Array(256);
    for (const at of [view.Projection, view.Model]) for (let k = 0; k < 4; k++) uniforms[at + k * 5] = 1;
    uniforms.set([0, ...row.day], view.Day);
    uniforms.set(sun.map(x => x * (row.side === "behind" ? 100 : -100)), view.Eye);
    uniforms.set(sun, view.Sun);
    uniforms[view.Cut] = 10000;
    uniforms[view.Aloft] = 1;
    // One triangle over the whole target.
    const vertices = new ArrayBuffer(120);
    [[-1, -1], [3, -1], [-1, 3]].forEach(([x, y], k) => {
      new Float32Array(vertices, k * 40, 5).set([x, y, 0, 0.5, 0.5]);
      new Uint8Array(vertices, k * 40 + 20, 4).set([...row.rgb, 255]);
      new Float32Array(vertices, k * 40 + 24, 4).set([...sun, THIN]);
    });
    const group = device.createBindGroup({ layout, entries: entries.map(({ binding }) => ({ binding, resource:
      binding === 0 ? { buffer: buffer(uniforms, GPUBufferUsage.UNIFORM) } : binding % 2 ? white.createView() : sampler })) });
    const pass = commands.beginRenderPass({ colorAttachments: [{ view: target.createView(), loadOp: "clear", storeOp: "store" }] });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, group);
    pass.setVertexBuffer(0, buffer(vertices, GPUBufferUsage.VERTEX));
    pass.draw(3);
    pass.end();
    commands.copyTextureToBuffer({ texture: target }, { buffer: read, offset: i * 256 }, [1, 1]);
  });
  device.queue.submit([commands.finish()]);
  await read.mapAsync(GPUMapMode.READ);
  const pixels = new Uint8Array(read.getMappedRange());
  const wrong = [];
  rows.forEach((row, i) => {
    const got = [...pixels.slice(i * 256, i * 256 + 3)];
    if (row.want.length !== 3 || got.some((x, k) => Math.abs(x - row.want[k]) > 2)) wrong.push(`${row.name}: drew ${got}, not ${row.want}`);
  });
  if (!rows.length || wrong.length) throw Error("Walk colours changed\n" + wrong.join("\n"));
  return rows.length;
}
