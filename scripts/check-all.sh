#!/usr/bin/env bash
# Run the checks of the CI workflow (.github/workflows/ci.yml) on this machine, in parallel lanes,
# and print one summary. Run it once per branch, before review and before a push.
#
#   scripts/check-all.sh            every check
#   scripts/check-all.sh --fast     skip the Rust tests of the API and agent crates and the
#                                   compile check of the Tauri shell
#
# Not covered: the installers of the `bundle` job (`npx tauri build` on three platforms). The
# Tauri shell is only compile-checked here (`cargo check -p madake-cad`).
#
# Logs go to $CHECK_LOG_DIR (default: a new temp directory). The total is compared with
# $CHECK_BUDGET seconds (default 180).
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
export PATH="$HOME/.cargo/bin:$PATH"
FAST=0
case "${1:-}" in
  "") ;;
  --fast) FAST=1 ;;
  *) echo "unknown option: $1 (use --fast or nothing)" >&2; exit 2 ;;
esac
LOG_DIR="${CHECK_LOG_DIR:-$(mktemp -d "${TMPDIR:-/tmp}/check-all.XXXXXX")}" || exit 1
mkdir -p "$LOG_DIR" || exit 1
: >"$LOG_DIR/results" || exit 1
# Ctrl-C stops the lanes too (background jobs of a script ignore it otherwise).
trap 'trap - TERM; kill 0' INT TERM

# step NAME COMMAND...: run one check, log it, and record "STATUS SECONDS NAME" in $LOG_DIR/results.
step() {
  local name=$1; shift
  local log="$LOG_DIR/$name.log" start end status
  start=$(date +%s)
  if "$@" >"$log" 2>&1; then status=PASS; else status=FAIL; fi
  end=$(date +%s)
  echo "$status $((end - start)) $name" >>"$LOG_DIR/results"
}

# Same packages as the `rust` job of ci.yml, then the compile check of the Tauri shell (its
# build script needs the built frontend in dist/).
rust_lane() {
  if [ "$FAST" = 1 ]; then
    step rust-test sh -c "cd src-tauri && cargo test --no-fail-fast -p madake-core -p madake-cli"
  else
    step rust-test sh -c "cd src-tauri && cargo test --no-fail-fast -p madake-core -p madake-mcp -p madake-agent -p madake-cli"
    step tauri-check sh -c "{ [ -d dist ] || npx vite build; } && cd src-tauri && cargo check -p madake-cad"
  fi
}

vitest_lane() { step vitest npx vitest run; }

types_lane() { step vue-tsc npx vue-tsc --noEmit; }

misc_lane() {
  step spec python3 scripts/gen_spec.py --check
  step freecad python3 -m unittest discover -s freecad-addon/tests
}

EXPECTED=6
[ "$FAST" = 1 ] && EXPECTED=5

echo "logs: $LOG_DIR"
start=$(date +%s)
rust_lane & r=$!
vitest_lane & v=$!
types_lane & t=$!
misc_lane & m=$!
wait $r $v $t $m
end=$(date +%s)

echo
sort -k3 "$LOG_DIR/results" | awk '{printf "%-5s %5ss  %s", $1, $2, $3; for (i = 4; i <= NF; i++) printf " %s", $i; print ""}'
echo "total $((end - start))s"
BUDGET="${CHECK_BUDGET:-180}"
if [ $((end - start)) -gt "$BUDGET" ]; then
  echo "WARN: over the ${BUDGET}s budget; find the slow steps and speed them up"
fi
recorded=$(wc -l <"$LOG_DIR/results" | tr -d ' ')
if [ "$recorded" != "$EXPECTED" ]; then
  echo "failed: $recorded of $EXPECTED checks reported a result; see the logs in $LOG_DIR"
  exit 1
fi
if grep -q '^FAIL' "$LOG_DIR/results"; then
  echo "failed; see the logs in $LOG_DIR"
  exit 1
fi
