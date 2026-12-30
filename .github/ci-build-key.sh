#!/usr/bin/env bash
# Prints hash=KEY for the compiled-code cache. Uses Git trees (paths, modes and contents), not the
# commit ID, so unrelated edits still hit.
set -euo pipefail

{
    blood --version
    clang --version
    wasm-ld --version
    printf '%s\n' "${ImageOS:-}" "${RUNNER_ARCH:-}"
    git ls-tree HEAD -- workspace.blood package.blood package.lock pkg apps assets fixtures web \
        tools/build tools/builder .github/ci-build-key.sh .github/workflows/ci.yml
} | sha256sum | awk '{print "hash=" $1}'
