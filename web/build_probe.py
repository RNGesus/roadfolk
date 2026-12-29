"""Build the isolated debug Wasm probe and print its verified path for test_abi.mjs."""

import os
from pathlib import Path
import re
import shutil
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from blood import WASM_FLAGS, is_local, limit_workers
from release_cache import cached_build

PACKAGES = ["platform", "sim"]


def prepare(root, workspace):
    pin = re.search(r'^\s*toolchain:\s*"([^"]+)"', (root / "workspace.blood").read_text(), re.MULTILINE)
    if not pin:
        raise RuntimeError("Missing workspace toolchain pin")
    for package in PACKAGES:
        shutil.copytree(root / "pkg" / package, workspace / package)
    shutil.copyfile(root / "package.lock", workspace / "package.lock")
    (workspace / "workspace.blood").write_text(f'''Workspace {{
      toolchain: "{pin[1]}"
      members: ["platform", "sim", "probe"]
    }}''')
    # Only the copy exposes the private layout_stride import to the probe.
    with (workspace / "platform/gpu.blood").open("a") as source:
        source.write("\npub fn probe_stride(l: VertexLayout) -> u32 needs { Gpu } { Gpu.layout_stride(l.raw) }\n")
    probe = workspace / "probe"
    probe.mkdir()
    shutil.copyfile(root / "web/probe.blood", probe / "probe.blood")
    (probe / "package.blood").write_text('''Package {
      name: "probe"
      src: "."
      deps: [Dep { name: "platform", allow_ffi: true }, Dep { name: "sim" }]
      ffi: Ffi {
        symbols: ["roadfolk_*", "probe_*"]
        common: Link { ld_flags: ["--allow-undefined", "--export-memory"] }
      }
    }''')


def build(root):
    env = os.environ.copy()
    reuse = is_local()
    if reuse:
        limit_workers(env)
    sources = [f"pkg/{package}" for package in PACKAGES] + ["web/probe.blood", "web/build_probe.py"]
    return cached_build(root, root / "target/abi/probe.wasm", ["blood", "build", "probe", *WASM_FLAGS],
                        env, reuse=reuse, sources=sources, prepare=prepare)


if __name__ == "__main__":
    try:
        print(build(ROOT))
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"ABI probe: {error}")
