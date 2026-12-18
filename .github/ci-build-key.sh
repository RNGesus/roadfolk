#!/usr/bin/env bash
# Exact keys for linked outputs. Use Git trees (paths, modes and contents),
# not just file contents or the commit ID, so unrelated edits still hit.
set -euo pipefail

{
    rustc -vV
    cargo -V
    git ls-tree HEAD -- Cargo.toml Cargo.lock rust-toolchain.toml .cargo crates assets vendor \
        .github/ci-build-key.sh .github/workflows/ci.yml
    printf '%s\n' "${ImageOS:-}" "${RUNNER_ARCH:-}" "${RUSTFLAGS:-}" "${CARGO_ENCODED_RUSTFLAGS:-}"
    case $1 in
        gameplay)
            cc -dumpfullversion
            ld --version
            printf '%s\n' "${CARGO_PROFILE_DEV_DEBUG:-}"
            ;;
        wasm)
            git ls-tree HEAD -- web tools/web-dev.py
            python3 --version
            ;;
        *) exit 2 ;;
    esac
} | sha256sum | awk '{print "hash=" $1}'
