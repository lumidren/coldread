#!/usr/bin/env bash
# Verifies the whole repo on this machine. No network, no installs.
#
#   bash scripts/check.sh          everything (ten to fifteen minutes)
#   bash scripts/check.sh --fast   unit tests, the walls, and that every number on a page matches its file
#
# GitHub Actions may be unavailable, so this script is the gate.
set -e
set -o pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
FAST=0
[ "$1" = "--fast" ] && FAST=1
PY="py -3.12"
command -v py >/dev/null 2>&1 || PY="python3"
step() { printf '\n== %s\n' "$1"; }

step "sealed seed: the one that was opened is the one that was promised"
test -s docs/sealed-seed.sha256
if git ls-files --error-unmatch .sealed/seed.txt >/dev/null 2>&1 && [ ! -f docs/results/sealed/OPENED ]; then
  echo "the sealed seed is tracked by git before the sealed run: stop"; exit 1
fi
if [ -f docs/results/sealed/OPENED ]; then
  $PY scripts/seed_check.py
fi

step "words the pages must not use as claims"
if grep -n -i -E "world'?s first|first ever|the first (ecu|engine computer|open)|impossible" README.md docs/*.md | grep -v -i "never use the words"; then
  echo "found a claim the brief forbids"; exit 1
fi
echo "none"

step "unit tests and the walls"
LOG="$(mktemp)"
run_tests() {
  if ! bash scripts/heavy.sh cargo test --offline -j 2 "$@" >"$LOG" 2>&1; then
    grep -E "FAILED|panicked|^error" -A 4 "$LOG" | head -40
    echo "tests failed"; exit 1
  fi
  grep -E "^test result: ok\. [1-9]" "$LOG"
}
if [ $FAST = 1 ]; then
  run_tests -p coldread-wire -p coldread-safety -p coldread-ecu -p coldread-link
  run_tests -p coldread-rig --test walls
  run_tests -p coldread-board --test pins --test guards
else
  run_tests --workspace
fi
rm -f "$LOG"

step "every number on a page matches its result file"
$PY scripts/readme_sync.py --check

if [ $FAST = 1 ]; then
  printf '\nfast check passed\n'
  exit 0
fi

step "release build of the bench and the app"
bash scripts/heavy.sh cargo build --offline -j 2 --release -p coldread-bench -p coldread-app -p coldread-desk 2>&1 | tail -1

step "smoke run: four Level 1 engines wake, start and are judged"
TMP="$(mktemp -d)"
./target/release/coldread-bench level1 --n 4 --out "$TMP" | tail -1
$PY - "$TMP/level1.json" <<'EOF'
import json, sys
d = json.load(open(sys.argv[1]))
ok = d['identified_wrong']['count'] == 0 and d['identified_correct']['count'] >= 3 and d['missed_deadlines'] == 0
print('correct %d of %d, wrong %d, missed deadlines %d' % (d['identified_correct']['count'], d['engines'], d['identified_wrong']['count'], d['missed_deadlines']))
sys.exit(0 if ok else 'smoke run failed')
EOF
rm -rf "$TMP"

step "the ARM build gives the same answers, on an emulated chip (skipped without QEMU and the ARM target)"
$PY scripts/arm_check.py --quick

step "two processes, joined only by wires, match one process to the last bit"
./target/release/desk 6 20 | tail -2

step "the app answers"
PORT=4759
./target/release/coldread-app --port $PORT >/dev/null 2>&1 &
APP=$!
trap 'kill $APP 2>/dev/null' EXIT
for _ in 1 2 3 4 5 6 7 8 9 10; do
  curl -s -m 2 "http://127.0.0.1:$PORT/api/state" >/dev/null 2>&1 && break
  sleep 0.5
done
curl -s -m 5 -X POST "http://127.0.0.1:$PORT/api/speed" -d '{"x":8}' >/dev/null
curl -s -m 5 -X POST "http://127.0.0.1:$PORT/api/hide" >/dev/null
sleep 2
curl -s -m 5 "http://127.0.0.1:$PORT/api/state" | $PY -c "
import json, sys
d = json.load(sys.stdin)
print('app phase after hide:', d['phase'])
sys.exit(0 if d['hidden'] and d['phase'] in ('Electrical', 'WaitCrank') else 'app did not start a session')
"
curl -s -m 5 "http://127.0.0.1:$PORT/" | grep -q -i "coldread"
kill $APP 2>/dev/null
trap - EXIT

step "hardware: netlists, copper, generated files, and that the checks can fail"
bash scripts/heavy.sh $PY hardware/tools/check_all.py

printf '\nfull check passed\n'
