import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const SCRIPT = fileURLToPath(new URL("../.github/ci-scope.sh", import.meta.url));

test("selective CI scope matches changed paths, including both sides of renames", (t) => {
  const root = mkdtempSync(join(tmpdir(), "roadfolk-ci-scope-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));

  const git = (...args) => {
    const result = spawnSync(
      "git",
      ["-c", "user.name=Test", "-c", "user.email=t@example.org", ...args],
      { cwd: root, encoding: "utf8" },
    );
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const scope = (base) => {
    const result = spawnSync("bash", [SCRIPT, base], { cwd: root, encoding: "utf8" });
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const touch = (name) => {
    const path = join(root, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, "");
  };

  git("init", "-q");
  touch("game");
  git("add", ".");
  git("commit", "-qm", "base", "--no-gpg-sign");
  const base = git("rev-parse", "HEAD");
  touch("apps/turntable/input with spaces");
  touch("README.md");
  git("add", ".");
  git("commit", "-qm", "tool", "--no-gpg-sign");
  assert.equal(scope(base), "tools_only=true\nsettlers=false");
  assert.equal(scope(""), "tools_only=false\nsettlers=true");
  git("mv", "game", "apps/turntable/game");
  git("commit", "-qm", "rename", "--no-gpg-sign");
  assert.equal(scope(git("rev-parse", "HEAD^")), "tools_only=false\nsettlers=false");
  assert.equal(scope(base), "tools_only=false\nsettlers=true");

  const changed = (...names) => {
    for (const name of names) touch(name);
    git("add", ".");
    git("commit", "-qm", "change", "--no-gpg-sign");
    return scope(git("rev-parse", "HEAD^"));
  };

  assert.equal(changed("apps/settlers/draw.blood"), "tools_only=true\nsettlers=true");
  for (const name of [
    "assets/walk-settlers.png",
    "pkg/vox/models.blood",
    "pkg/walk/carriers.blood",
    "pkg/scene/sprites.blood",
    "apps/native/settlement.blood",
  ]) {
    assert.equal(changed(name), "tools_only=false\nsettlers=true", name);
  }
  assert.equal(
    changed("apps/native/main.blood", "pkg/pixfolk/gestures.blood"),
    "tools_only=false\nsettlers=true",
  );
  git("mv", "apps/settlers/draw.blood", "apps/turntable/draw.blood");
  git("commit", "-qm", "move tool", "--no-gpg-sign");
  assert.equal(scope(git("rev-parse", "HEAD^")), "tools_only=true\nsettlers=true");
  assert.equal(
    changed("pkg/sim/roads.blood", "pkg/pixfolk/README.md"),
    "tools_only=false\nsettlers=false",
  );
});
