#!/bin/sh
set -eu
exec "$(dirname "$0")/build" --shots "$(pwd -P)" "$@"
