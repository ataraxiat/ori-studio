#!/bin/sh
# One spec 8.3 decision run from a committed state: the benchmarks and the
# held-out set one pattern at a time, the broad run side by side, then the
# decision facts. usage: scripts/cp-instructions/decision-run.sh <label> [jobs]
# CP_INSTRUCTIONS_BROAD=skip leaves out the broad run; CP_INSTRUCTIONS_MOVE_SEARCH=off
# builds without the named-move search.
set -eu
label=${1:?label, e.g. round-0}
jobs=${2:-8}
root=$(git rev-parse --show-toplevel)
cd "$root"
if ! git diff --quiet HEAD --; then
  echo "refusing: tracked files differ from HEAD; a decision run needs a committed state" >&2
  exit 1
fi
: "${CP_INSTRUCTIONS_CORPUS:?set CP_INSTRUCTIONS_CORPUS to the Flat-Folder examples directory}"
out=artifacts/cp-instructions/decision-$label
mkdir -p "$out"
{
  echo "commit $(git rev-parse HEAD)"
  echo "corpus $CP_INSTRUCTIONS_CORPUS at $(git -C "$CP_INSTRUCTIONS_CORPUS" rev-parse HEAD)"
  echo "started $(date '+%Y-%m-%d %H:%M:%S')"
} > "$out/meta.txt"
# A decision run measures the named-move search; CP_INSTRUCTIONS_MOVE_SEARCH=off
# builds without it, to check the guided-collapse gate (spec 8.4).
if [ "${CP_INSTRUCTIONS_MOVE_SEARCH:-on}" = off ]; then
  echo "move-search off" >> "$out/meta.txt"
  cargo build --release -p oristudio-sequence --bins --no-default-features
else
  cargo build --release -p oristudio-sequence --bins --features move-search
fi
bin=target/release/cp-instructions-report
"$bin" --set benchmarks --out "$out/benchmarks" > "$out/benchmarks.log" 2>&1
echo "benchmarks done $(date '+%H:%M:%S')" >> "$out/meta.txt"
"$bin" --set held-out --decision-run --out "$out/held-out" > "$out/held-out.log" 2>&1
echo "held-out done $(date '+%H:%M:%S')" >> "$out/meta.txt"
if [ "${CP_INSTRUCTIONS_BROAD:-run}" = skip ]; then
  # The rules read only the benchmarks and held-out; a rerun that only
  # re-applies them after a defect fix may leave the broad run to the next
  # full decision run.
  echo "broad skipped (CP_INSTRUCTIONS_BROAD=skip)" >> "$out/meta.txt"
else
  "$bin" --set broad --decision-run --jobs "$jobs" --no-pictures --out "$out/broad" > "$out/broad.log" 2>&1
  echo "broad done $(date '+%H:%M:%S')" >> "$out/meta.txt"
fi
target/release/cp-instructions-decision "$out" > "$out/decision.md"
echo "finished $(date '+%Y-%m-%d %H:%M:%S')" >> "$out/meta.txt"
cat "$out/decision.md"
