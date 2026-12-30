// Portable turntable comparisons. No display or GPU needed.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync,
  unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const template = join(rootDir, "tools/turntable.html");
let binary;
let launched;

function png(rows, channels) {
  const chunk = (name, body) => {
    const type = Buffer.from(name);
    const out = Buffer.alloc(12 + body.length);
    out.writeUInt32BE(body.length, 0);
    type.copy(out, 4);
    body.copy(out, 8);
    out.writeUInt32BE(crc32(Buffer.concat([type, body])), 8 + body.length);
    return out;
  };
  const width = rows[0].length / channels;
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(rows.length, 4);
  ihdr[8] = 8;
  ihdr[9] = channels === 4 ? 6 : 2;
  const raw = Buffer.concat(rows.flatMap(row => [Buffer.from([0]), row]));
  const compressed = deflateSync(raw);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", compressed.subarray(0, 5)),
    chunk("IDAT", compressed.subarray(5)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function capture(directory, frames = 4, width = 1) {
  mkdirSync(directory);
  const first = basename(directory).charCodeAt(0);
  for (let index = 0; index < frames; index++) {
    const row = Buffer.alloc(width * 3);
    for (let pixel = 0; pixel < width; pixel++) row.set([10 + index, 30, first], pixel * 3);
    const name = `ironmine-${String(frames).padStart(3, "0")}-${String(index).padStart(3, "0")}.png`;
    writeFileSync(join(directory, name), png([row], 3));
  }
  return directory;
}

function includes(text, part) {
  assert.ok(text.includes(part), `expected ${JSON.stringify(text)} to include ${JSON.stringify(part)}`);
}

function zip(left, right) {
  assert.equal(left.length, right.length);
  return left.map((value, index) => [value, right[index]]);
}

function decodeCapture(page) {
  const marker = "const capture = ";
  const start = page.indexOf(marker);
  assert.notEqual(start, -1, "missing generated capture");
  const source = page.slice(start + marker.length);
  return JSON.parse(source.slice(0, source.indexOf(";\n")));
}

function run(args, cwd, out, code = 0) {
  const result = spawnSync(binary, [...args, "--out", out], {
    cwd,
    env: { ...process.env, ROADFOLK_TURNTABLE_TEMPLATE: template },
    encoding: "utf8",
  });
  assert.ifError(result.error);
  assert.equal(result.status, code, `${result.stdout}\n${result.stderr}`.trim());
  return code ? result.stderr : result.stdout;
}

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "roadfolk-turntable-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const state = {
    root,
    out: join(root, "view.html"),
    invoke(args, code = 0) {
      return run(args, root, state.out, code);
    },
  };
  return state;
}

before(() => {
  binary = join(rootDir, "target/release/turntable");
  // Exercise relative paths from another directory, outside the checkout.
  const scratch = mkdtempSync(join(tmpdir(), "roadfolk-turntable-"));
  try {
    const directory = capture(join(scratch, "one view"));
    const launch = spawnSync(join(rootDir, "tools/turntable"),
      ["IronMine", basename(directory), "--out", "nested/view.html"], {cwd: scratch, encoding: "utf8"});
    assert.equal(launch.status, 0, launch.stderr);
    launched = readFileSync(join(scratch, "nested/view.html"));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

test("launcher and direct binary produce the same viewer", (t) => {
  const { root, out, invoke } = fixture(t);
  invoke(["IronMine", capture(join(root, "one view"))]);
  assert.deepEqual(readFileSync(out), launched);
});

test("mixed or incomplete captures are rejected", (t) => {
  const { root, out, invoke } = fixture(t);
  const first = capture(join(root, "v1"));
  includes(invoke(["IronMine", first, capture(join(root, "v2"), 6)], 2), "same frame count");
  includes(invoke(["IronMine", first, capture(join(root, "v3"), 4, 2)], 2), "same --size");
  unlinkSync(join(first, "ironmine-004-003.png"));
  includes(invoke(["IronMine", first], 2), "missing or mixed");
  assert.equal(existsSync(out), false);
});

test("blind order keeps each parts view with its model", (t) => {
  const { root, out, invoke } = fixture(t);
  const normal = [capture(join(root, "left")), capture(join(root, "right"))];
  const parts = [capture(join(root, "a")), capture(join(root, "b"))];
  includes(invoke(["IronMine", ...normal, "--parts", parts[0]], 2), "one --parts directory");
  const lines = invoke(["IronMine", ...normal, "--blind", "--parts", ...parts]).trimEnd().split("\n");
  assert.equal(lines.length, 2);
  const [key, output] = lines;
  assert.equal(output, realpathSync(out));
  if (key.startsWith(`A = ${normal[1]},`)) {
    normal.reverse();
    parts.reverse();
  }
  assert.equal(key, `A = ${normal[0]}, B = ${normal[1]}`);
  const page = readFileSync(out, "utf8");
  assert.equal(page.includes(root), false);
  assert.equal(page.includes("/*CAPTURES*/"), false);
  const data = decodeCapture(page);
  assert.equal(data.blind, true);
  for (const [name, sources] of [["images", normal], ["parts", parts]]) {
    for (const [urls, directory] of zip(data[name], sources)) {
      const files = readdirSync(directory).filter(file => file.endsWith(".png")).sort()
        .map(file => join(directory, file));
      for (const [url, path] of zip(urls, files)) {
        const comma = url.indexOf(",");
        assert.notEqual(comma, -1);
        assert.equal(url.slice(0, comma), "data:image/png;base64");
        assert.deepEqual(Buffer.from(url.slice(comma + 1), "base64"), readFileSync(path));
      }
    }
  }
});

test("invalid last frame never publishes a partial viewer", async (t) => {
  const { root, out, invoke } = fixture(t);
  const directory = capture(join(root, "current"));
  const last = join(directory, "ironmine-004-003.png");
  const data = readFileSync(last);
  const badCrc = Buffer.from(data);
  badCrc[40] ^= 1;
  const cases = new Map([
    ["trailing data", Buffer.concat([data, Buffer.from("extra")])],
    ["missing IEND", data.subarray(0, data.length - 12)],
    ["bad CRC", badCrc],
  ]);
  for (const [name, corrupt] of cases) {
    await t.test(name, () => {
      writeFileSync(last, corrupt);
      includes(invoke(["IronMine", directory], 2), `${basename(last)}: bad`);
      assert.equal(existsSync(out), false);
    });
  }
  writeFileSync(out, launched);
  writeFileSync(last, data.subarray(0, data.length - 25)); // Interrupted while writing the last frame.
  includes(invoke(["IronMine", directory], 2), basename(last));
  assert.deepEqual(readFileSync(out), launched);
  assert.deepEqual(readdirSync(root).sort(), [basename(directory), basename(out)].sort());
});

test("cli options and frame limits", async (t) => {
  const state = fixture(t);
  const { root, invoke } = state;
  for (const kind of ["</script>", "*", ""]) {
    await t.test(`kind ${JSON.stringify(kind)}`, () => {
      includes(invoke([kind, root], 2), "model name");
    });
  }
  includes(invoke(["IronMine", root, "--blind"], 2), "two for --blind");
  for (const frames of [3, 121]) {
    includes(invoke(["IronMine", capture(join(root, String(frames)), frames)], 2), "missing or mixed");
  }
  state.out = join(root, "invalid.txt");
  includes(invoke(["IronMine", root], 2), ".html");
});
