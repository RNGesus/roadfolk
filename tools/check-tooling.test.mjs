// Exercise the real Blood policy against a tiny Git checkout, including names with spaces.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";

const interpreter = "py" + "thon3";

test("the tooling gate rejects new files, commands and stale or repeated exceptions", t => {
  const cwd = mkdtempSync(join(tmpdir(), "roadfolk policy "));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  execFileSync("git", ["init", "-q"], { cwd });
  function put(path, data) {
    mkdirSync(join(cwd, dirname(path)), { recursive: true });
    writeFileSync(join(cwd, path), data);
  }
  const check = code => {
    const result = spawnSync("blood", ["run", "tools/check-tooling.blood"], { cwd, encoding: "utf8" });
    assert.equal(result.status, code, result.stderr);
    return result.stderr;
  };
  const legacy = "tools/legacy-tooling.txt";
  put(legacy, "");
  copyFileSync("tools/check-tooling.blood", join(cwd, "tools/check-tooling.blood"));
  copyFileSync("workspace.blood", join(cwd, "workspace.blood"));
  put("tools/good.sh", `# ${interpreter} is not needed\nexec blood run example`);
  check(0);
  const bad = {
    "two words.py": "",
    "nested/pyproject.toml": "",
    "tools/runner": `#!/usr/bin/env ${interpreter}`,
    "src/x.blood": `std.sys.command(\"${interpreter}\")`,
    "tools/x.mjs": `execFileSync('/usr/bin/${interpreter}.12', [])`,
    ".github/workflows/test.yml": "run: pe" + "rl -v",
  };
  for (const [file, contents] of Object.entries(bad)) put(file, contents);
  execFileSync("git", ["add", "."], { cwd });
  const errors = check(1);
  for (const file of Object.keys(bad)) assert.ok(errors.includes(file), errors);
  put(legacy, Object.entries(bad).map(([path, value]) => value ? `${path}: ${value}` : path).join("\n"));
  check(0);
  put("src/x.blood", `${bad["src/x.blood"]}\n${bad["src/x.blood"]}`);
  assert.match(check(1), /src\/x.blood/);
  put("src/x.blood", "");
  assert.match(check(1), /obsolete exception/);
});
