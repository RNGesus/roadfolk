# Checking a committed build in isolation

Use [`tools/build`](../README.md#release-builds) for edits and repeated builds.
Use `tools/isolated` to answer a different question: can **HEAD** build offline
without anything left in this checkout, and what files would we ship? It ignores
uncommitted edits, including staged files. It never writes to the release cache.

## Casket

Tested with Casket 0.1.0 in a Linux x86-64 LXC, a merged `/usr` layout,
LLVM 22 under `/usr/lib/llvm-22`, and the usual EGL, GLES3 and X11 development
packages. The optional helper needs Bash, Git, tar, jq, the pinned Blood install
under `${BLOOD_HOME:-$HOME/.blood}/toolchains/`, and a host that allows user and
mount namespaces. It does **not** make a host-independent sysroot: the action
sees the host's read-only `/usr` and libraries. Use only with trusted sources.

```sh
# Once, outside isolation: seed Blood's locked packages for this revision.
tools/blood.py pkg fetch
mkdir -p target
# Each destination must be absent, with an existing parent.
tools/isolated desktop "$PWD/target/clean-desktop"
target/clean-desktop/out/roadfolk --headless --seed 7 --minutes 5
tools/isolated sheets "$PWD/target/clean-sheets"
```

The [launcher](../tools/isolated) snapshots the two manifests, lockfile, `apps/`,
`pkg/` and shipped settler atlas from one Git commit. It stages the locked Blood
package directories and small receipt files, not Git mirrors or compiler objects.
The [action](../tools/isolated.jq) gets private writable copies, home and temporary
storage. Blood builds with `--frozen` and no network. If the cache is incomplete,
run `pkg fetch` for the committed lockfile; there is no fallback to a host build.

Only `out/roadfolk` or `out/settler-comparisons/` is published. The latter runs
`settlers --compare` without leaving the generator, its compilation products or
intermediate workspaces behind. The desktop executable still needs the matching
checkout's runtime assets. Casket's [workspace model](https://github.com/anomalyco/casket/tree/v0.1.0)
is for cooperative builds, not a security boundary or remote execution service.

## Release cache decision

On `67f01553` with Blood 0.0.26, the new Blood builder and the previous Python
builder produced byte-identical desktop and headless executables. A warm desktop
check took about 0.02 s with `tools/build` versus 0.05 s with the old launcher
(single observations, not a throughput estimate). A fresh isolated desktop build
with three workers took 28.7 s. Its executable differed byte-for-byte, but the
6,000-tick run above matched the normal checksum `47faf8edae5f3215`. All 49
isolated comparison PNGs matched `target/release/settlers --compare` byte for byte.
Keep isolation opt-in: it avoids leaked build products, not compilation work.

[Thorn 0.3.17](https://github.com/anomalyco/thorn/tree/v0.3.17) could package and
reuse an **already compiled** headless executable. Its first package build took
7.74 s including fetching libc; a warm hit took 0.01 s. That hit does not check
Blood sources or compile anything, so it isn't a replacement for the release cache.
To reproduce the packaging probe, put just the executable in `src/headless` next
to this `thorn.js` in a temporary directory, then run `thorn build` twice and
`thorn run -- headless --seed 42 --minutes 1` there with a scratch `THORN_HOME`
outside `src/`:

```js
export default thorn.build({
  name: "rf-headless",
  source: "./src",
  requires: [thorn.import("libc")],
  script: 'mkdir -p "$out/bin"; cp headless "$out/bin/headless"',
})
```

The packaged run matched the host checksum `8a21bab0304b1a29`. Trying the same
with the real desktop binary failed Thorn's runtime audit: it required glibc
2.38, newer than Thorn's 2.36. The tested registry also lacked an LLVM 22
recipe and `libGLESv2.so.2` was not permitted as a host driver dependency.
Revisit a source build when the toolchain and graphics dependencies can be
provided by recipes. Do not bypass the audit or silently substitute host libraries.
