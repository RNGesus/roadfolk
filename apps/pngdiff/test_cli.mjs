// Black-box checks for the native comparison CLI and screenshot directory runner.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync, existsSync, linkSync, mkdirSync, mkdtempSync, readdirSync,
  readFileSync, rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { before, test } from "node:test";
import { fileURLToPath } from "node:url";
import zlib from "node:zlib";

const ROOT = path.resolve(fileURLToPath(new URL("../..", import.meta.url)));
const TOOLS = path.join(ROOT, "tools");

function png(rows, channels, filters = null) {
  const chunk = (name, body) => {
    const type = Buffer.from(name, "ascii");
    const length = Buffer.alloc(4);
    length.writeUInt32BE(body.length, 0);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(zlib.crc32(Buffer.concat([type, body])) >>> 0, 0);
    return Buffer.concat([length, type, body, crc]);
  };
  const width = rows[0].length / channels;
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(rows.length, 4);
  ihdr[8] = 8;
  ihdr[9] = channels === 4 ? 6 : 2;
  let previous = Buffer.alloc(rows[0].length);
  const raw = Buffer.alloc(rows.reduce((sum, row) => sum + row.length + 1, 0));
  let at = 0;
  const kinds = filters ?? Array(rows.length).fill(0);
  for (let r = 0; r < rows.length; r++) {
    const row = rows[r];
    const kind = kinds[r];
    raw[at++] = kind;
    if (kind === 0) {
      raw.set(row, at);
      at += row.length;
      previous = row;
      continue;
    }
    for (let i = 0; i < row.length; i++) {
      const value = row[i];
      const left = i >= channels ? row[i - channels] : 0;
      const up = previous[i];
      const corner = i >= channels ? previous[i - channels] : 0;
      const p = left + up - corner;
      let paeth = left;
      let nearest = Math.abs(p - left);
      for (const candidate of [up, corner]) {
        const distance = Math.abs(p - candidate);
        if (distance < nearest) {
          nearest = distance;
          paeth = candidate;
        }
      }
      const bias = [0, left, up, Math.floor((left + up) / 2), paeth][kind];
      raw[at++] = (value - bias) & 0xff;
    }
    previous = row;
  }
  const compressed = zlib.deflateSync(raw);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", compressed.subarray(0, 5)),
    chunk("IDAT", compressed.subarray(5)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function build(entry, name) {
  const result = spawnSync(path.join(TOOLS, "build"), [entry, name], { cwd: ROOT, encoding: "utf8" });
  assert.ifError(result.error);
  assert.equal(result.status, 0, `build ${entry} failed:\n${result.stdout}${result.stderr}`);
  return path.join(ROOT, "target/release", name);
}

let pngdiff;
let pixels;
before(() => {
  pngdiff = build("pngdiff.main", "pngdiff");
  pixels = build("pngdiff.pixels.main", "pixels");
});

function run(argv, options = {}) {
  const result = spawnSync(argv[0], argv.slice(1), { encoding: "utf8", ...options });
  assert.ifError(result.error);
  return result;
}

function tempRoot(t) {
  const root = mkdtempSync(path.join(tmpdir(), "roadfolk-pngdiff-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

function compareFixture(t) {
  const root = tempRoot(t);
  return {
    root,
    base: path.join(root, "base.png"),
    newFile: path.join(root, "new.png"),
    overlay: path.join(root, "overlay.png"),
  };
}

function compare(state, code, ...options) {
  const result = run([pngdiff, state.base, state.newFile, ...options]);
  assert.equal(result.status, code, `stdout:\n${result.stdout}\nstderr:\n${result.stderr}`);
  return result;
}

function walkFiles(dir, match = () => true) {
  const files = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) files.push(...walkFiles(full, match));
    else if (match(full, entry.name)) files.push(full);
  }
  return files;
}

function repeatBytes(bytes, count) {
  return Buffer.concat(Array.from({ length: count }, () => bytes));
}

function reportsFor(exe, root, reference) {
  return (args = [], code = 0) => {
    const result = run([exe, root, "--reference", reference, ...args]);
    assert.equal(result.status, code, `stdout:\n${result.stdout}\nstderr:\n${result.stderr}`);
    if (code) return result.stderr;
    const lines = result.stdout.split(/\r?\n/);
    if (lines.at(-1) === "") lines.pop();
    return lines.map(line => JSON.parse(line));
  };
}

function captureCheck(exe, mode, target, code = 0) {
  const result = run([exe, "--check", mode, "--", target]);
  assert.equal(result.status, code, `stdout:\n${result.stdout}\nstderr:\n${result.stderr}`);
  return result;
}

test("all filters and opaque RGB match RGBA", (t) => {
  const state = compareFixture(t);
  const rows = Array.from({ length: 5 }, (_, j) =>
    Buffer.from(Array.from({ length: 12 }, (_, i) => (i * j + i * 31 + j * 73) % 256)));
  const opaque = rows.map(row => {
    const out = Buffer.alloc((row.length / 3) * 4);
    for (let i = 0; i < row.length / 3; i++) {
      out[i * 4] = row[i * 3];
      out[i * 4 + 1] = row[i * 3 + 1];
      out[i * 4 + 2] = row[i * 3 + 2];
      out[i * 4 + 3] = 0xff;
    }
    return out;
  });
  writeFileSync(state.base, png(rows, 3, [0, 1, 2, 3, 4]));
  writeFileSync(state.newFile, png(opaque, 4, [4, 3, 2, 1, 0]));
  const result = compare(state, 0, "--out", state.overlay);
  assert.equal(result.stdout.trim(), "0/20 pixels differ (0.0000%), PSNR inf, bbox -");
  assert.equal(existsSync(state.overlay), false);
});

test("alpha, RGB and the overlay", (t) => {
  const state = compareFixture(t);
  const pixel = Buffer.from([0x06, 0x09, 0x0c, 0xff]);
  const pair = Buffer.concat([pixel, pixel]);
  writeFileSync(state.base, png([pair, pair], 4));
  writeFileSync(state.newFile, png([
    Buffer.concat([pixel, Buffer.from([0x06, 0x09, 0x0c, 0xf5])]),
    Buffer.concat([Buffer.from([0x0a, 0x09, 0x0c, 0xff]), pixel]),
  ], 4));
  const out = path.join(state.root, "sub dir", "overlay.png");
  let result = compare(state, 1, "--out", out);
  assert.equal(result.stdout.trim(), "2/4 pixels differ (50.0000%), PSNR 39.5 dB, bbox (0, 0, 1, 1)");
  const dim = Buffer.from([0x02, 0x03, 0x04, 0xff]);
  const highlight = Buffer.from([0xff, 0x20, 0xa0, 0xff]);
  writeFileSync(state.base, png([Buffer.concat([dim, highlight]), Buffer.concat([highlight, dim])], 4));
  state.newFile = out;
  compare(state, 0);
});

test("threshold uses the exact percentage even when display rounds down", (t) => {
  const state = compareFixture(t);
  writeFileSync(state.base, png([Buffer.alloc(128 * 3)], 3));
  writeFileSync(state.newFile, png([Buffer.concat([Buffer.alloc(67 * 3), Buffer.alloc(61 * 3, 0xff)])], 3));
  const result = compare(state, 1, "--threshold", "47.6562");
  assert.ok(result.stdout.includes("61/128 pixels differ (47.6562%)"));
  assert.ok(result.stdout.includes("bbox (67, 0, 127, 0)"));
  compare(state, 0, "--threshold=47.65625", "--out", state.overlay);
  assert.equal(existsSync(state.overlay), true);
  for (const bad of ["-1", "101", "NaN", "inf", "text"]) {
    compare(state, 2, "--threshold", bad);
  }
});

test("protect inputs even through links", (t) => {
  const state = compareFixture(t);
  const white = png([Buffer.alloc(3, 0xff)], 3);
  const black = png([Buffer.alloc(3)], 3);
  writeFileSync(state.base, white);
  writeFileSync(state.newFile, black);
  const hard = path.join(state.root, "hard");
  linkSync(state.base, hard);
  symlinkSync(state.newFile, state.overlay);
  for (const out of [state.base, state.newFile, hard, state.overlay, `${state.root}/missing/../base.png`]) {
    assert.ok(compare(state, 2, "--out", out).stderr.includes("must not overwrite"));
  }
  assert.deepEqual(readFileSync(state.base), white);
  assert.deepEqual(readFileSync(state.newFile), black);
});

test("suite reports missing and changed shots", (t) => {
  const root = tempRoot(t);
  const baseDir = path.join(root, "base");
  const newDir = path.join(root, "new");
  const outDir = path.join(root, "diffs");
  for (const dir of [path.join(baseDir, "walk"), path.join(newDir, "walk")]) {
    mkdirSync(dir, { recursive: true });
  }
  const white = png([Buffer.alloc(3, 0xff)], 3);
  const black = png([Buffer.alloc(3)], 3);
  for (const dir of [baseDir, newDir]) {
    writeFileSync(path.join(dir, "same.png"), white);
  }
  writeFileSync(path.join(baseDir, "walk", "changed.png"), white);
  writeFileSync(path.join(newDir, "walk", "changed.png"), black);
  writeFileSync(path.join(baseDir, "missing.png"), white);
  const env = { ...process.env, PNGDIFF_BIN: pngdiff };
  const shots = (...args) => run([path.join(TOOLS, "shots.sh"), "compare", ...args], { cwd: ROOT, env });
  let result = shots(baseDir, newDir, "--out", outDir);
  assert.equal(result.status, 1, result.stderr);
  const lines = result.stdout.split(/\r?\n/);
  if (lines.at(-1) === "") lines.pop();
  assert.equal(lines.length, 3);
  assert.ok(result.stdout.includes("missing.png: missing from NEW"));
  assert.deepEqual(walkFiles(outDir, (_, name) => name.endsWith(".png")),
    [path.join(outDir, "walk", "changed.png")]);

  writeFileSync(path.join(newDir, "same.png"), Buffer.from("damaged"));
  result = shots(baseDir, newDir);
  assert.equal(result.status, 2);
  assert.ok(result.stdout.includes("same.png:"));
});

test("sizes and malformed PNG", (t) => {
  const state = compareFixture(t);
  const valid = png([Buffer.alloc(6, 0xff)], 3);
  const brokenChunk = Buffer.concat([
    Buffer.from([0, 0, 0, 1]), Buffer.from("tEXtX"), Buffer.alloc(4),
  ]);
  const cases = [
    valid.subarray(0, valid.length - 1),
    Buffer.concat([valid.subarray(0, valid.length - 1), Buffer.from([valid[valid.length - 1] ^ 1])]),
    Buffer.from("not PNG"),
    Buffer.concat([valid, Buffer.from("x")]),
    Buffer.concat([valid.subarray(0, 33), brokenChunk, valid.subarray(33)]),
  ];
  for (const data of cases) {
    writeFileSync(state.base, data);
    writeFileSync(state.newFile, data);
    compare(state, 2);
  }
  writeFileSync(state.base, valid);
  writeFileSync(state.newFile, png([Buffer.alloc(3, 0xff)], 3));
  assert.ok(compare(state, 2).stderr.includes("sizes differ"));
});

test("runner validates stills, sampling and motion", (t) => {
  const root = tempRoot(t);
  const first = path.join(root, "00.png");
  const last = path.join(root, "59.png");
  // A standard deviation of exactly one in blue qualifies. Alpha is ignored.
  const rgbRow = repeatBytes(Buffer.from([20, 30, 40, 20, 30, 42]), 640);
  const rgbaRow = repeatBytes(Buffer.from([20, 30, 40, 0, 20, 30, 42, 255]), 640);
  writeFileSync(first, png(Array(720).fill(rgbRow), 3));
  writeFileSync(last, png(Array(720).fill(rgbaRow), 4));
  let result = captureCheck(pixels, "still", first);
  assert.equal(result.stdout.trim(), "");
  const expected = createHash("sha256");
  for (let i = 0; i < 720; i++) expected.update(rgbRow);
  const digest = expected.digest("hex");
  for (const file of [first, last]) {
    result = captureCheck(pixels, "sampling", file);
    assert.equal(result.stdout.trim(), digest);
  }
  result = captureCheck(pixels, "motion", root, 1);
  assert.ok(result.stderr.includes("No movement"), result.stderr);
  const movedRow = Buffer.concat([rgbRow.subarray(0, rgbRow.length - 1), Buffer.from([0x29])]);
  writeFileSync(last, png([...Array(719).fill(rgbRow), movedRow], 3));
  result = captureCheck(pixels, "motion", root);
  assert.equal(result.stdout.trim(), "");
  writeFileSync(last, png(Array(719).fill(rgbRow), 3));
  for (const [mode, target] of [["still", last], ["motion", root]]) {
    result = captureCheck(pixels, mode, target, 1);
    assert.ok(result.stderr.includes("expected 1280x720"), result.stderr);
  }
  const flatRow = repeatBytes(Buffer.from([255, 255, 255, 0, 255, 255, 254, 255]), 640);
  writeFileSync(last, png(Array(720).fill(flatRow), 4));
  for (const mode of ["still", "sampling"]) {
    result = captureCheck(pixels, mode, last, 1);
    assert.ok(result.stderr.includes("Bad presentation"), result.stderr);
  }
});

test("still and motion order, thresholds and alpha", (t) => {
  const root = tempRoot(t);
  const reference = tempRoot(t);
  const reports = reportsFor(pixels, root, reference);
  // The first pixel differs only in alpha. The others straddle each cutoff.
  const beforeImage = png([Buffer.alloc(7 * 4)], 4);
  const rgb = [[0, 0, 0], [2, 0, 0], [0, 3, 0], [0, 0, 8], [0, 9, 0], [0, 0, 32], [0, 33, 255]];
  const afterImage = png([Buffer.from(rgb.flat())], 3);
  for (const name of ['z "quoted"', "a"]) {
    writeFileSync(path.join(reference, `${name}-webgpu.png`), beforeImage);
    writeFileSync(path.join(root, `${name}-webgpu.png`), afterImage);
  }
  for (const [dir, data] of [[reference, beforeImage], [root, afterImage]]) {
    const folder = path.join(dir, "walk", "webgpu");
    mkdirSync(folder, { recursive: true });
    for (const index of ["59", "00"]) {
      writeFileSync(path.join(folder, `${index}.png`), data);
    }
  }
  const metrics = {
    pixels: 7, changed: 6, over2: 5, over8: 3, over32: 1, maximum: 255,
    meanAbsoluteRGB: (2 / 7 + 45 / 7 + 295 / 7) / 3,
  };
  assert.deepEqual(reports(), [
    { scene: "a", ...metrics },
    { scene: 'z "quoted"', ...metrics },
    { scene: "walk", frame: 1, ...metrics },
    { scene: "walk", frame: 178, ...metrics },
  ]);
  assert.deepEqual(
    walkFiles(root, (_, name) => name.endsWith("-diff.png")).map(file => path.basename(file)).sort(),
    ["a-diff.png", 'z "quoted"-diff.png'],
  );
});

test("ground counts separate lattice and interpolated noise", (t) => {
  const root = tempRoot(t);
  const reference = tempRoot(t);
  const reports = reportsFor(pixels, root, reference);
  const a = [132, 98, 28], b = [110, 82, 23];
  const na = [255, 255, 39], nb = [0, 1, 39];
  const la = [127, 127, 255], lb = [127, 127, 0];
  // Repeated coarse difference, exact thresholds, unchanged material,
  // mismatched coordinates and inconsistent hash output.
  const samples = [
    [a, b, la, lb, na, nb],
    [a, [124, 98, 28], la, lb, na, nb],
    [a, b, [255, 0, 250], [255, 0, 0], [250, 125, 252], [0, 95, 2]],
    [na, nb, la, lb, na, nb],
    [a, b, la, [128, 127, 0], na, nb],
    [a, b, la, [127, 127, 85], na, nb],
  ];
  const scenes = ["animals", "walk", "forest"];
  let paths;
  for (const scene of scenes) {
    paths = [];
    for (const prefix of ["", "lattice-", "noise-"]) {
      for (const dir of [reference, root]) {
        paths.push(path.join(dir, `${prefix}${scene}-webgpu.png`));
      }
    }
    paths.forEach((file, index) => {
      const pixels = samples.map(sample => sample[index]);
      writeFileSync(file, png([Buffer.from(pixels.flat())], 3));
    });
  }
  assert.deepEqual(reports(["--ground"]), scenes.map(scene => ({
    scene,
    selected: 3,
    atLimit: 1,
    lowerHashAtLeast250: 3,
    fineAtLeast250: 1,
    coarseOver30: 2,
    coarseOver30AndColourOver8: 1,
    cells: { "-1,-1": 2 },
  })));
  assert.deepEqual(readdirSync(root).filter(name => name.endsWith("-diff.png")), []);
  copyFileSync(paths[0], paths[4]);
  assert.ok(reports(["--ground"], 1).includes("No matching ground"));
  writeFileSync(paths[4], png([Buffer.alloc(3)], 3));
  assert.ok(reports(["--ground"], 1).includes("Different sizes"));
});

test("bad capture sets", (t) => {
  const root = tempRoot(t);
  const reference = tempRoot(t);
  const reports = reportsFor(pixels, root, reference);
  assert.ok(reports([], 2).includes("No captures found"));
  const afterImage = path.join(root, "x-webgpu.png");
  writeFileSync(afterImage, png([Buffer.alloc(3)], 3));
  const beforeImage = path.join(reference, "x-webgpu.png");
  assert.ok(reports([], 1).includes(path.basename(beforeImage)));
  writeFileSync(beforeImage, png([Buffer.alloc(6)], 3));
  assert.ok(reports([], 1).includes("Different sizes"));
  writeFileSync(beforeImage, Buffer.from("bad"));
  assert.ok(reports([], 1).includes("invalid or unsupported PNG"));
  writeFileSync(beforeImage, readFileSync(afterImage));
  symlinkSync(beforeImage, path.join(root, "x-diff.png"));
  assert.ok(reports([], 1).includes("must not overwrite"));
});
