#!/usr/bin/env bash
# Runs every test, and fails if one of them skipped itself.
#
# Tests that need a GPU print SKIPPED and pass on a machine without one. In CI that would hide a
# missing software driver.
set -euo pipefail

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

cargo test --workspace --locked 2>&1 | tee "$log"

if grep --quiet SKIPPED "$log"; then
  echo "FAILED: these tests were skipped:" >&2
  grep SKIPPED "$log" >&2
  exit 1
fi
